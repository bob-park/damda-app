//! Tags: one list per workspace in `tags.json` (the truth), indexed in `tags`; pages carry tag ids.

pub mod commands;
pub mod model;
pub mod repository;
pub mod store;

pub use model::Tag;

use crate::domain::pages::{self, PageMeta};
use crate::domain::workspaces;
use crate::shared::error::{AppError, AppResult};
use model::{COLORS, TagFile};
use rusqlite::Connection;
use std::path::{Path, PathBuf};

const MAX_NAME_CHARS: usize = 40;

fn clean_name(name: &str) -> AppResult<String> {
    let name = name.trim();
    if name.is_empty() || name.chars().count() > MAX_NAME_CHARS {
        return Err(AppError::InvalidInput(format!(
            "a tag name has 1 to {MAX_NAME_CHARS} characters"
        )));
    }
    Ok(name.to_string())
}

/// Writes the file, then the index: the file is the truth.
fn persist(conn: &Connection, ws_dir: &Path, ws_id: &str, file: &TagFile) -> AppResult<()> {
    store::write(ws_dir, file)?;
    repository::replace_all(conn, ws_id, &file.tags)
}

/// The workspace (id and folder) that owns tag `id`, with its tag file.
fn owner(conn: &Connection, notes: &Path, id: &str) -> AppResult<(String, PathBuf, TagFile)> {
    let ws_id = repository::workspace_of(conn, id)?
        .ok_or_else(|| AppError::NotFound(format!("tag {id}")))?;
    let dir = workspaces::store::dir_of(notes, &ws_id)?;
    let file = store::read(&dir)?;
    Ok((ws_id, dir, file))
}

pub fn list(conn: &Connection, ws_id: &str) -> AppResult<Vec<Tag>> {
    repository::list(conn, ws_id)
}

/// A new tag, or the existing one when the name is already taken (ignoring case).
pub fn create(conn: &Connection, notes: &Path, ws_id: &str, name: &str) -> AppResult<Tag> {
    let name = clean_name(name)?;
    let dir = workspaces::store::dir_of(notes, ws_id)?;
    let mut file = store::read(&dir)?;
    if let Some(existing) = file
        .tags
        .iter()
        .find(|t| t.name.to_lowercase() == name.to_lowercase())
    {
        return Ok(existing.clone());
    }
    let tag = Tag {
        id: uuid::Uuid::new_v4().hyphenated().to_string(),
        name,
        color: COLORS[file.tags.len() % COLORS.len()].to_string(),
        position: file.tags.iter().map(|t| t.position).fold(0.0, f64::max) + 1.0,
        extra: serde_json::Map::new(),
    };
    file.tags.push(tag.clone());
    persist(conn, &dir, ws_id, &file)?;
    Ok(tag)
}

pub fn update(
    conn: &Connection,
    notes: &Path,
    id: &str,
    name: Option<&str>,
    color: Option<&str>,
) -> AppResult<Tag> {
    let name = name.map(clean_name).transpose()?;
    if let Some(color) = color
        && !COLORS.contains(&color)
    {
        return Err(AppError::InvalidInput(format!("not a tag color: {color}")));
    }
    let (ws_id, dir, mut file) = owner(conn, notes, id)?;
    let tag = file
        .tags
        .iter_mut()
        .find(|t| t.id == id)
        .ok_or_else(|| AppError::NotFound(format!("tag {id}")))?;
    if let Some(name) = name {
        tag.name = name;
    }
    if let Some(color) = color {
        tag.color = color.to_string();
    }
    let updated = tag.clone();
    persist(conn, &dir, &ws_id, &file)?;
    Ok(updated)
}

/// Takes the tag off every page that has it, then removes it from the list.
pub fn delete(conn: &Connection, notes: &Path, id: &str) -> AppResult<()> {
    let (ws_id, dir, mut file) = owner(conn, notes, id)?;
    for page_id in repository::pages_with(conn, id)? {
        let tags = pages::get(conn, notes, &page_id)?
            .tags
            .into_iter()
            .filter(|t| t != id)
            .collect();
        pages::set_tags(conn, notes, &page_id, tags, false)?;
    }
    file.tags.retain(|t| t.id != id);
    persist(conn, &dir, &ws_id, &file)
}

/// Sets a page's tags to the given ids, in order; repeats and ids that are not tags of the
/// page's workspace are dropped. Ids the page already carries that the tag list does not know
/// (a tag made on another Mac whose `tags.json` has not arrived) are kept, in front.
pub fn set_page_tags(
    conn: &Connection,
    notes: &Path,
    page_id: &str,
    tag_ids: &[String],
) -> AppResult<PageMeta> {
    let ws_id = pages::get_meta(conn, page_id)?.workspace_id;
    let known = repository::list(conn, &ws_id)?;
    let mut tags: Vec<String> = pages::get(conn, notes, page_id)?
        .tags
        .into_iter()
        .filter(|id| !known.iter().any(|t| &t.id == id))
        .collect();
    for id in tag_ids {
        if known.iter().any(|t| &t.id == id) && !tags.contains(id) {
            tags.push(id.clone());
        }
    }
    pages::set_tags(conn, notes, page_id, tags, true)
}

/// Forgets the tag index of a workspace (its `tags.json` is not touched).
pub fn drop_index(conn: &Connection, ws_id: &str) -> AppResult<()> {
    repository::delete_workspace(conn, ws_id)
}

/// Makes the tag index of one workspace equal to its `tags.json`. A file that cannot be read
/// (half-synced, hand-edited, from a version we do not understand) is left alone with a
/// warning and the index keeps what it had: tags must never keep the notes from opening.
pub fn reindex(conn: &Connection, notes: &Path, ws_id: &str) -> AppResult<()> {
    match store::read(&workspaces::store::dir_of(notes, ws_id)?) {
        Ok(file) => repository::replace_all(conn, ws_id, &file.tags),
        Err(e) => {
            log::warn!("skipping tags.json of workspace {ws_id}: {e}");
            Ok(())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::{pages, workspaces};
    use crate::shared::db;
    use crate::shared::error::AppError;
    use rusqlite::Connection;
    use std::path::Path;

    fn setup() -> (Connection, tempfile::TempDir, String) {
        let dir = tempfile::tempdir().unwrap();
        let conn = db::open_in_memory().unwrap();
        workspaces::store::init(dir.path(), "Personal").unwrap();
        workspaces::reindex_all(&conn, dir.path()).unwrap();
        let ws = workspaces::list(&conn).unwrap()[0].id.clone();
        (conn, dir, ws)
    }

    fn page_file(notes: &Path, ws: &str, id: &str) -> String {
        let path = workspaces::store::dir_of(notes, ws)
            .unwrap()
            .join(format!("pages/{id}.json"));
        std::fs::read_to_string(path).unwrap()
    }

    #[test]
    fn create_trims_bounds_and_cycles_colors() {
        let (conn, dir, ws) = setup();
        let a = create(&conn, dir.path(), &ws, "  rust  ").unwrap();
        let b = create(&conn, dir.path(), &ws, "k8s").unwrap();
        assert_eq!((a.name.as_str(), a.color.as_str()), ("rust", "gray"));
        assert_eq!(b.color, "brown");
        assert!(b.position > a.position);
        for bad in ["", "  ", &"가".repeat(41)] {
            assert!(matches!(
                create(&conn, dir.path(), &ws, bad),
                Err(AppError::InvalidInput(_))
            ));
        }
        let names: Vec<String> = list(&conn, &ws)
            .unwrap()
            .into_iter()
            .map(|t| t.name)
            .collect();
        assert_eq!(names, vec!["rust", "k8s"]);
    }

    #[test]
    fn create_returns_the_existing_tag_for_the_same_name_ignoring_case() {
        let (conn, dir, ws) = setup();
        let a = create(&conn, dir.path(), &ws, "Rust").unwrap();
        assert_eq!(create(&conn, dir.path(), &ws, "rUST ").unwrap(), a);
        assert_eq!(list(&conn, &ws).unwrap().len(), 1);
    }

    #[test]
    fn update_renames_and_recolors_and_rejects_unknown_colors() {
        let (conn, dir, ws) = setup();
        let a = create(&conn, dir.path(), &ws, "rust").unwrap();
        let renamed = update(&conn, dir.path(), &a.id, Some("Rust lang"), None).unwrap();
        assert_eq!(
            (renamed.name.as_str(), renamed.color.as_str()),
            ("Rust lang", "gray")
        );
        assert_eq!(
            update(&conn, dir.path(), &a.id, None, Some("red"))
                .unwrap()
                .color,
            "red"
        );
        assert!(matches!(
            update(&conn, dir.path(), &a.id, None, Some("#ff0000")),
            Err(AppError::InvalidInput(_))
        ));
        assert_eq!(
            store::read(&workspaces::store::dir_of(dir.path(), &ws).unwrap())
                .unwrap()
                .tags[0]
                .name,
            "Rust lang"
        );
    }

    #[test]
    fn set_page_tags_drops_unknown_ids_and_duplicates() {
        let (conn, dir, ws) = setup();
        let a = create(&conn, dir.path(), &ws, "a").unwrap().id;
        let b = create(&conn, dir.path(), &ws, "b").unwrap().id;
        let page = pages::create(&conn, dir.path(), &ws, None).unwrap().id;

        let ids = vec![b.clone(), "nope".to_string(), a.clone(), b.clone()];
        let meta = set_page_tags(&conn, dir.path(), &page, &ids).unwrap();
        assert_eq!(meta.tags, vec![b.clone(), a.clone()]);
        assert_eq!(pages::list(&conn, &ws).unwrap()[0].tags, vec![b, a]);
    }

    #[test]
    fn delete_removes_the_tag_from_every_page_file() {
        let (conn, dir, ws) = setup();
        let a = create(&conn, dir.path(), &ws, "a").unwrap().id;
        let b = create(&conn, dir.path(), &ws, "b").unwrap().id;
        let p1 = pages::create(&conn, dir.path(), &ws, None).unwrap().id;
        let p2 = pages::create(&conn, dir.path(), &ws, None).unwrap().id;
        set_page_tags(&conn, dir.path(), &p1, &[a.clone(), b.clone()]).unwrap();
        set_page_tags(&conn, dir.path(), &p2, &[a.clone()]).unwrap();
        let edited = pages::get(&conn, dir.path(), &p1).unwrap().updated_at;

        delete(&conn, dir.path(), &a).unwrap();

        assert_eq!(
            pages::get(&conn, dir.path(), &p1).unwrap().tags,
            vec![b.clone()]
        );
        assert!(pages::get(&conn, dir.path(), &p2).unwrap().tags.is_empty());
        assert!(!page_file(dir.path(), &ws, &p2).contains(&a));
        // Losing a tag is not an edit of the page.
        assert_eq!(
            pages::get(&conn, dir.path(), &p1).unwrap().updated_at,
            edited
        );
        let left: Vec<String> = list(&conn, &ws)
            .unwrap()
            .into_iter()
            .map(|t| t.id)
            .collect();
        assert_eq!(left, vec![b]);
    }

    #[test]
    fn an_unknown_tag_id_in_a_page_file_survives_other_edits() {
        let (conn, dir, ws) = setup();
        let page = pages::create(&conn, dir.path(), &ws, None).unwrap().id;
        let foreign = "9b6f1a52-3c4d-4e5f-8a9b-0c1d2e3f4a5b";
        pages::set_tags(&conn, dir.path(), &page, vec![foreign.to_string()], false).unwrap();

        pages::rename(&conn, dir.path(), &page, "Renamed").unwrap();
        assert!(page_file(dir.path(), &ws, &page).contains(foreign));
    }

    #[test]
    fn reindex_rebuilds_tags_and_page_tags_from_files() {
        let (conn, dir, ws) = setup();
        let a = create(&conn, dir.path(), &ws, "a").unwrap();
        let page = pages::create(&conn, dir.path(), &ws, None).unwrap().id;
        set_page_tags(&conn, dir.path(), &page, &[a.id.clone()]).unwrap();

        let fresh = db::open_in_memory().unwrap();
        workspaces::reindex_all(&fresh, dir.path()).unwrap();
        assert_eq!(list(&fresh, &ws).unwrap(), vec![a.clone()]);
        assert_eq!(pages::list(&fresh, &ws).unwrap()[0].tags, vec![a.id]);
    }

    #[test]
    fn tags_are_separate_per_workspace() {
        let (conn, dir, ws) = setup();
        let other = workspaces::create(&conn, dir.path(), "Work").unwrap().id;
        let a = create(&conn, dir.path(), &ws, "shared name").unwrap();
        let b = create(&conn, dir.path(), &other, "shared name").unwrap();
        assert_ne!(a.id, b.id);
        assert_eq!(list(&conn, &other).unwrap(), vec![b]);

        // A page cannot carry a tag of another workspace.
        let page = pages::create(&conn, dir.path(), &other, None).unwrap().id;
        assert!(
            set_page_tags(&conn, dir.path(), &page, &[a.id])
                .unwrap()
                .tags
                .is_empty()
        );
    }

    #[test]
    fn unknown_fields_in_tags_json_survive_a_rewrite() {
        let (conn, dir, ws) = setup();
        let ws_dir = workspaces::store::dir_of(dir.path(), &ws).unwrap();
        std::fs::write(
            ws_dir.join("tags.json"),
            r#"{"tags":[{"id":"9b6f1a52-3c4d-4e5f-8a9b-0c1d2e3f4a5b","name":"old","color":"blue","position":1.0,"emoji":"🦀"}],"schema":2}"#,
        )
        .unwrap();
        workspaces::reindex_all(&conn, dir.path()).unwrap();
        create(&conn, dir.path(), &ws, "new").unwrap();

        let raw = std::fs::read_to_string(ws_dir.join("tags.json")).unwrap();
        assert!(raw.contains("🦀") && raw.contains("\"schema\": 2"), "{raw}");
        assert_eq!(list(&conn, &ws).unwrap().len(), 2);
    }

    #[test]
    fn an_unreadable_tags_file_does_not_stop_reindexing() {
        let (conn, dir, ws) = setup();
        let page = pages::create(&conn, dir.path(), &ws, None).unwrap().id;
        let ws_dir = workspaces::store::dir_of(dir.path(), &ws).unwrap();
        for broken in [
            "{\"tags\":",
            r#"{"tags":[{"id":"x","name":"no color"}]}"#,
            "[]",
        ] {
            std::fs::write(ws_dir.join("tags.json"), broken).unwrap();
            workspaces::reindex_all(&conn, dir.path()).unwrap();
            assert_eq!(pages::list(&conn, &ws).unwrap()[0].id, page, "{broken}");
            // The file is left for a person (or a newer version) to sort out.
            assert_eq!(
                std::fs::read_to_string(ws_dir.join("tags.json")).unwrap(),
                broken
            );
        }
    }

    #[test]
    fn set_page_tags_keeps_ids_the_tag_list_does_not_know() {
        let (conn, dir, ws) = setup();
        let a = create(&conn, dir.path(), &ws, "a").unwrap().id;
        let page = pages::create(&conn, dir.path(), &ws, None).unwrap().id;
        let foreign = "9b6f1a52-3c4d-4e5f-8a9b-0c1d2e3f4a5b".to_string();
        pages::set_tags(&conn, dir.path(), &page, vec![foreign.clone()], false).unwrap();

        // The picker only knows `a`; the id from elsewhere must survive the save.
        let meta = set_page_tags(&conn, dir.path(), &page, &[a.clone()]).unwrap();
        assert_eq!(meta.tags, vec![foreign.clone(), a]);
        assert_eq!(
            set_page_tags(&conn, dir.path(), &page, &[]).unwrap().tags,
            vec![foreign]
        );
    }
}
