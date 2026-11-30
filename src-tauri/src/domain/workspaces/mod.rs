//! Workspaces: separate note spaces, one folder each under `<notes_dir>/workspaces/`.
//! The `workspace.json` files are the truth; the `workspaces` table is their index.

pub mod commands;
pub mod model;
pub mod repository;
pub mod store;

pub use model::Workspace;

use crate::domain::{pages, search, tags};
use crate::shared::error::{AppError, AppResult};
use rusqlite::Connection;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

const MAX_NAME_CHARS: usize = 80;

fn clean_name(name: &str) -> AppResult<String> {
    let name = name.trim();
    if name.is_empty() || name.chars().count() > MAX_NAME_CHARS {
        return Err(AppError::InvalidInput(format!(
            "a workspace name has 1 to {MAX_NAME_CHARS} characters"
        )));
    }
    Ok(name.to_string())
}

/// The workspace as stored on disk (with the fields this version does not know), or `NotFound`.
fn stored(notes: &Path, id: &str) -> AppResult<Workspace> {
    store::read_all(notes)?
        .into_iter()
        .find(|ws| ws.id == id)
        .ok_or_else(|| AppError::NotFound(format!("workspace {id}")))
}

/// `NotFound` unless the workspace is indexed.
pub fn require(conn: &Connection, id: &str) -> AppResult<()> {
    repository::get(conn, id)?
        .map(|_| ())
        .ok_or_else(|| AppError::NotFound(format!("workspace {id}")))
}

/// Removes a workspace from every index. Files are not touched.
fn forget(conn: &Connection, id: &str) -> AppResult<()> {
    search::drop_index(conn, id)?;
    pages::drop_index(conn, id)?;
    tags::drop_index(conn, id)?;
    repository::delete(conn, id)
}

pub fn list(conn: &Connection) -> AppResult<Vec<Workspace>> {
    repository::list(conn)
}

/// A new empty workspace, placed last.
pub fn create(conn: &Connection, notes: &Path, name: &str) -> AppResult<Workspace> {
    let name = clean_name(name)?;
    let last = repository::list(conn)?.last().map_or(0.0, |ws| ws.position);
    let ws = Workspace {
        id: uuid::Uuid::new_v4().hyphenated().to_string(),
        name,
        icon: None,
        position: last + 1.0,
        created_at: SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_millis() as i64),
        extra: serde_json::Map::new(),
    };
    store::write(notes, &ws)?;
    repository::upsert(conn, &ws)?;
    Ok(ws)
}

pub fn rename(conn: &Connection, notes: &Path, id: &str, name: &str) -> AppResult<Workspace> {
    let name = clean_name(name)?;
    let mut ws = stored(notes, id)?;
    ws.name = name;
    store::write(notes, &ws)?;
    repository::upsert(conn, &ws)?;
    Ok(ws)
}

/// Only an empty workspace can go, and never the last one: notes are not deleted wholesale.
pub fn delete(conn: &Connection, notes: &Path, id: &str) -> AppResult<()> {
    stored(notes, id)?;
    if repository::list(conn)?.len() <= 1 {
        return Err(AppError::InvalidInput(
            "the last workspace cannot be deleted".into(),
        ));
    }
    // Checks the files, not the index: the files are the truth. Trashed pages count.
    store::remove_empty(notes, id)?;
    forget(conn, id)
}

/// Makes the index equal to the files: the workspaces, then the pages of each.
pub fn reindex_all(conn: &Connection, notes: &Path) -> AppResult<()> {
    let on_disk = store::read_all(notes)?;
    for ws in &on_disk {
        repository::upsert(conn, ws)?;
        tags::reindex(conn, notes, &ws.id)?;
        pages::reindex(conn, notes, &ws.id)?;
    }
    for indexed in repository::list(conn)? {
        if !on_disk.iter().any(|ws| ws.id == indexed.id) {
            forget(conn, &indexed.id)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::pages;
    use crate::shared::db;
    use crate::shared::error::AppError;
    use rusqlite::Connection;

    fn setup() -> (Connection, tempfile::TempDir) {
        let dir = tempfile::tempdir().unwrap();
        let conn = db::open_in_memory().unwrap();
        store::init(dir.path(), "Personal").unwrap();
        reindex_all(&conn, dir.path()).unwrap();
        (conn, dir)
    }

    #[test]
    fn create_appends_and_lists_by_position() {
        let (conn, dir) = setup();
        let work = create(&conn, dir.path(), "  Work  ").unwrap();
        let names: Vec<String> = list(&conn).unwrap().into_iter().map(|w| w.name).collect();
        assert_eq!(names, vec!["Personal", "Work"]);
        assert_eq!(work.name, "Work");
        assert_eq!(store::read_all(dir.path()).unwrap().len(), 2);
    }

    #[test]
    fn workspace_names_are_trimmed_and_bounded() {
        let (conn, dir) = setup();
        let id = list(&conn).unwrap()[0].id.clone();
        for bad in ["", "   ", &"가".repeat(81)] {
            assert!(matches!(
                create(&conn, dir.path(), bad),
                Err(AppError::InvalidInput(_))
            ));
            assert!(matches!(
                rename(&conn, dir.path(), &id, bad),
                Err(AppError::InvalidInput(_))
            ));
        }
        assert_eq!(
            rename(&conn, dir.path(), &id, " 회사 ").unwrap().name,
            "회사"
        );
        assert_eq!(store::read_all(dir.path()).unwrap()[0].name, "회사");
        assert_eq!(list(&conn).unwrap()[0].name, "회사");
    }

    #[test]
    fn delete_refuses_a_workspace_with_pages_and_the_last_workspace() {
        let (conn, dir) = setup();
        let first = list(&conn).unwrap()[0].id.clone();
        assert!(matches!(
            delete(&conn, dir.path(), &first),
            Err(AppError::InvalidInput(_))
        ));

        let work = create(&conn, dir.path(), "Work").unwrap().id;
        let page = pages::create(&conn, dir.path(), &work, None).unwrap();
        assert!(matches!(
            delete(&conn, dir.path(), &work),
            Err(AppError::InvalidInput(_))
        ));
        assert!(pages::get(&conn, dir.path(), &page.id).is_ok());

        delete(&conn, dir.path(), &first).unwrap();
        let left: Vec<String> = list(&conn).unwrap().into_iter().map(|w| w.id).collect();
        assert_eq!(left, vec![work]);
        assert!(!store::dir_of(dir.path(), &first).unwrap().exists());
    }

    #[test]
    fn mutating_an_unknown_workspace_is_not_found() {
        let (conn, dir) = setup();
        let missing = "0b6f1a52-3c4d-4e5f-8a9b-0c1d2e3f4a5b";
        assert!(matches!(
            rename(&conn, dir.path(), missing, "x"),
            Err(AppError::NotFound(_))
        ));
        assert!(matches!(
            delete(&conn, dir.path(), missing),
            Err(AppError::NotFound(_))
        ));
    }

    #[test]
    fn reindex_all_rebuilds_workspaces_and_pages_from_files() {
        let (conn, dir) = setup();
        let work = create(&conn, dir.path(), "Work").unwrap().id;
        let page = pages::create(&conn, dir.path(), &work, None).unwrap();

        let fresh = db::open_in_memory().unwrap();
        reindex_all(&fresh, dir.path()).unwrap();
        assert_eq!(list(&fresh).unwrap(), list(&conn).unwrap());
        assert_eq!(pages::list(&fresh, &work).unwrap()[0].id, page.id);

        // A workspace folder removed behind the app's back disappears from the index, pages too.
        std::fs::remove_dir_all(store::dir_of(dir.path(), &work).unwrap()).unwrap();
        reindex_all(&fresh, dir.path()).unwrap();
        assert_eq!(list(&fresh).unwrap().len(), 1);
        assert!(pages::list(&fresh, &work).unwrap().is_empty());
    }
}
