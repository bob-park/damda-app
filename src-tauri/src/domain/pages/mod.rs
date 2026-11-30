//! Pages: one JSON file per page (the source of truth) plus a rebuildable SQLite index.
//!
//! Every mutation writes the file first and the index second, so a crash in between
//! leaves the truth intact and `reindex` repairs the rest.

pub mod commands;
pub mod model;
pub mod repository;
pub mod store;

pub use model::{Page, PageKind, PageMeta};

use crate::shared::error::{AppError, AppResult};
use rusqlite::Connection;
use std::collections::HashSet;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

const MAX_TITLE_CHARS: usize = 500;
/// Below this distance between two siblings, a midpoint is no longer trusted.
const MIN_GAP: f64 = 1e-6;

fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as i64)
}

/// Reads the page file, applies `change`, stamps `updated_at`, writes the file, then the index.
fn mutate(
    conn: &Connection,
    root: &Path,
    id: &str,
    change: impl FnOnce(&mut Page),
) -> AppResult<PageMeta> {
    let mut page = store::read(root, id)?;
    change(&mut page);
    page.updated_at = now();
    store::write(root, &page)?;
    let meta = page.meta();
    repository::upsert(conn, &meta)?;
    Ok(meta)
}

/// Makes the index equal to the page files. Returns the number of pages.
pub fn reindex(conn: &Connection, root: &Path) -> AppResult<usize> {
    let pages = store::read_all(root)?;
    let tx = conn.unchecked_transaction()?;
    for page in &pages {
        repository::upsert(&tx, &page.meta())?;
    }
    let keep: HashSet<&str> = pages.iter().map(|p| p.id.as_str()).collect();
    repository::delete_missing(&tx, &keep)?;
    tx.commit()?;
    Ok(pages.len())
}

pub fn list(conn: &Connection) -> AppResult<Vec<PageMeta>> {
    repository::list(conn)
}

pub fn get(root: &Path, id: &str) -> AppResult<Page> {
    store::read(root, id)
}

fn require_parent(conn: &Connection, parent_id: Option<&str>) -> AppResult<()> {
    match parent_id {
        Some(pid) if repository::get_meta(conn, pid)?.is_none() => {
            Err(AppError::NotFound(format!("page {pid}")))
        }
        _ => Ok(()),
    }
}

/// A new empty page, placed after its last sibling.
pub fn create(conn: &Connection, root: &Path, parent_id: Option<&str>) -> AppResult<Page> {
    require_parent(conn, parent_id)?;
    let last = repository::siblings(conn, parent_id)?
        .last()
        .map(|s| s.position);
    let at = now();
    let page = Page {
        id: uuid::Uuid::new_v4().hyphenated().to_string(),
        parent_id: parent_id.map(str::to_string),
        title: String::new(),
        icon: None,
        kind: PageKind::Page,
        position: last.unwrap_or(0.0) + 1.0,
        created_at: at,
        updated_at: at,
        trashed_at: None,
        content: serde_json::Value::Array(Vec::new()),
        extra: serde_json::Map::new(),
    };
    store::write(root, &page)?;
    repository::upsert(conn, &page.meta())?;
    Ok(page)
}

/// An empty title is allowed; the UI shows "Untitled".
pub fn rename(conn: &Connection, root: &Path, id: &str, title: &str) -> AppResult<PageMeta> {
    let title: String = title.trim().chars().take(MAX_TITLE_CHARS).collect();
    mutate(conn, root, id, |p| p.title = title)
}

pub fn set_icon(
    conn: &Connection,
    root: &Path,
    id: &str,
    icon: Option<&str>,
) -> AppResult<PageMeta> {
    mutate(conn, root, id, |p| p.icon = icon.map(str::to_string))
}

pub fn save_content(
    conn: &Connection,
    root: &Path,
    id: &str,
    content: serde_json::Value,
) -> AppResult<PageMeta> {
    if !content.is_array() {
        return Err(AppError::InvalidInput("content must be an array".into()));
    }
    mutate(conn, root, id, |p| p.content = content)
}

/// Moves `id` under `parent_id` (None = top level), placed just before `before_id` (None = last).
pub fn move_to(
    conn: &Connection,
    root: &Path,
    id: &str,
    parent_id: Option<&str>,
    before_id: Option<&str>,
) -> AppResult<PageMeta> {
    // Every check runs before anything is written.
    store::read(root, id)?;
    require_parent(conn, parent_id)?;
    if let Some(pid) = parent_id
        && (pid == id || repository::ancestors(conn, pid)?.iter().any(|a| a == id))
    {
        return Err(AppError::InvalidInput(
            "a page cannot be moved into itself or its own subpage".into(),
        ));
    }
    let mut siblings = repository::siblings(conn, parent_id)?;
    siblings.retain(|s| s.id != id);

    let position = match before_id {
        None => siblings.last().map_or(0.0, |s| s.position) + 1.0,
        Some(before) => {
            let Some(i) = siblings.iter().position(|s| s.id == before) else {
                return Err(AppError::InvalidInput(format!(
                    "page {before} is not a child of the target parent"
                )));
            };
            let next = siblings[i].position;
            let prev = if i == 0 {
                next - 1.0
            } else {
                siblings[i - 1].position
            };
            if next - prev >= MIN_GAP {
                (prev + next) / 2.0
            } else {
                // shortcut: renumbers every sibling file; fine below a few thousand siblings,
                // switch to a string-based order key if folders grow past that.
                // New slots sit above every current position and are written last sibling
                // first, so the order is right after each write, even if a later one fails.
                let base = siblings.last().map_or(0.0, |s| s.position).ceil();
                for (n, sibling) in siblings.iter().enumerate().rev() {
                    let mut page = store::read(root, &sibling.id)?;
                    page.position = base + if n < i { n + 1 } else { n + 2 } as f64;
                    store::write(root, &page)?;
                    repository::upsert(conn, &page.meta())?;
                }
                base + (i + 1) as f64
            }
        }
    };

    mutate(conn, root, id, |p| {
        p.parent_id = parent_id.map(str::to_string);
        p.position = position;
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shared::db;
    use crate::shared::error::AppError;
    use rusqlite::Connection;
    use serde_json::json;
    use std::fs;
    use std::path::Path;

    fn setup() -> (Connection, tempfile::TempDir) {
        let dir = tempfile::tempdir().unwrap();
        store::init(dir.path()).unwrap();
        (db::open_in_memory().unwrap(), dir)
    }

    fn file(root: &Path, id: &str) -> std::path::PathBuf {
        root.join("pages").join(format!("{id}.json"))
    }

    /// Ids of the non-trashed children of `parent`, in list order.
    fn children(conn: &Connection, parent: Option<&str>) -> Vec<String> {
        list(conn)
            .unwrap()
            .into_iter()
            .filter(|p| p.parent_id.as_deref() == parent)
            .map(|p| p.id)
            .collect()
    }

    #[test]
    fn create_appends_after_existing_siblings() {
        let (conn, dir) = setup();
        let a = create(&conn, dir.path(), None).unwrap();
        let b = create(&conn, dir.path(), None).unwrap();
        let child = create(&conn, dir.path(), Some(&a.id)).unwrap();

        assert!(model::is_valid_id(&a.id));
        assert_eq!((a.title.as_str(), &a.kind), ("", &PageKind::Page));
        assert_eq!(a.content, json!([]));
        assert!(b.position > a.position);
        assert_eq!(children(&conn, None), vec![a.id.clone(), b.id]);
        assert_eq!(children(&conn, Some(&a.id)), vec![child.id.clone()]);
        assert_eq!(get(dir.path(), &child.id).unwrap(), child);
    }

    #[test]
    fn create_under_unknown_parent_is_not_found() {
        let (conn, dir) = setup();
        let missing = "0b6f1a52-3c4d-4e5f-8a9b-0c1d2e3f4a5b";
        assert!(matches!(
            create(&conn, dir.path(), Some(missing)),
            Err(AppError::NotFound(_))
        ));
        assert_eq!(fs::read_dir(dir.path().join("pages")).unwrap().count(), 0);
    }

    #[test]
    fn rename_trims_and_updates_file_and_index() {
        let (conn, dir) = setup();
        let a = create(&conn, dir.path(), None).unwrap();

        let meta = rename(&conn, dir.path(), &a.id, "  Tips  ").unwrap();
        assert_eq!(meta.title, "Tips");
        assert!(meta.updated_at >= a.updated_at);
        assert_eq!(get(dir.path(), &a.id).unwrap().title, "Tips");
        assert_eq!(list(&conn).unwrap()[0].title, "Tips");

        let long = "가".repeat(600);
        let meta = rename(&conn, dir.path(), &a.id, &long).unwrap();
        assert_eq!(meta.title.chars().count(), 500);
    }

    #[test]
    fn set_icon_sets_and_clears() {
        let (conn, dir) = setup();
        let a = create(&conn, dir.path(), None).unwrap();
        let meta = set_icon(&conn, dir.path(), &a.id, Some("🍚")).unwrap();
        assert_eq!(meta.icon.as_deref(), Some("🍚"));
        assert_eq!(list(&conn).unwrap()[0].icon.as_deref(), Some("🍚"));
        set_icon(&conn, dir.path(), &a.id, None).unwrap();
        assert_eq!(get(dir.path(), &a.id).unwrap().icon, None);
    }

    #[test]
    fn save_content_rejects_non_array_and_keeps_old_content() {
        let (conn, dir) = setup();
        let a = create(&conn, dir.path(), None).unwrap();
        let blocks = json!([{ "type": "paragraph", "content": "hi" }]);
        save_content(&conn, dir.path(), &a.id, blocks.clone()).unwrap();

        let err = save_content(&conn, dir.path(), &a.id, json!({ "not": "array" }));
        assert!(matches!(err, Err(AppError::InvalidInput(_))));
        assert_eq!(get(dir.path(), &a.id).unwrap().content, blocks);
    }

    #[test]
    fn mutating_a_missing_page_is_not_found() {
        let (conn, dir) = setup();
        let missing = "0b6f1a52-3c4d-4e5f-8a9b-0c1d2e3f4a5b";
        assert!(matches!(
            rename(&conn, dir.path(), missing, "x"),
            Err(AppError::NotFound(_))
        ));
    }

    #[test]
    fn move_to_before_sibling_orders_between() {
        let (conn, dir) = setup();
        let a = create(&conn, dir.path(), None).unwrap().id;
        let b = create(&conn, dir.path(), None).unwrap().id;
        let c = create(&conn, dir.path(), None).unwrap().id;

        move_to(&conn, dir.path(), &c, None, Some(&b)).unwrap();
        assert_eq!(children(&conn, None), vec![a.clone(), c.clone(), b.clone()]);

        // Before the first sibling, then back to last, then into a parent.
        move_to(&conn, dir.path(), &b, None, Some(&a)).unwrap();
        assert_eq!(children(&conn, None), vec![b.clone(), a.clone(), c.clone()]);
        move_to(&conn, dir.path(), &b, None, None).unwrap();
        assert_eq!(children(&conn, None), vec![a.clone(), c.clone(), b.clone()]);
        let meta = move_to(&conn, dir.path(), &b, Some(&a), None).unwrap();
        assert_eq!(meta.parent_id.as_deref(), Some(a.as_str()));
        assert_eq!(get(dir.path(), &b).unwrap().parent_id, Some(a.clone()));
        assert_eq!(children(&conn, None), vec![a, c]);
    }

    #[test]
    fn move_before_a_page_that_is_not_a_sibling_is_rejected() {
        let (conn, dir) = setup();
        let a = create(&conn, dir.path(), None).unwrap().id;
        let child = create(&conn, dir.path(), Some(&a)).unwrap().id;
        let b = create(&conn, dir.path(), None).unwrap().id;
        assert!(matches!(
            move_to(&conn, dir.path(), &b, None, Some(&child)),
            Err(AppError::InvalidInput(_))
        ));
    }

    #[test]
    fn move_into_own_descendant_is_rejected() {
        let (conn, dir) = setup();
        let a = create(&conn, dir.path(), None).unwrap().id;
        let b = create(&conn, dir.path(), Some(&a)).unwrap().id;
        let c = create(&conn, dir.path(), Some(&b)).unwrap().id;
        let before = fs::read(file(dir.path(), &a)).unwrap();

        for target in [&a, &b, &c] {
            assert!(matches!(
                move_to(&conn, dir.path(), &a, Some(target), None),
                Err(AppError::InvalidInput(_))
            ));
        }
        assert_eq!(fs::read(file(dir.path(), &a)).unwrap(), before);
        assert_eq!(children(&conn, None), vec![a]);
    }

    #[test]
    fn positions_are_renumbered_when_the_gap_runs_out() {
        let (conn, dir) = setup();
        let a = create(&conn, dir.path(), None).unwrap().id;
        let b = create(&conn, dir.path(), None).unwrap().id;
        let mut expected = vec![a];
        for _ in 0..60 {
            let n = create(&conn, dir.path(), None).unwrap().id;
            move_to(&conn, dir.path(), &n, None, Some(&b)).unwrap();
            expected.push(n);
        }
        expected.push(b);

        assert_eq!(children(&conn, None), expected);
        // The files agree with the index after a rebuild.
        reindex(&conn, dir.path()).unwrap();
        assert_eq!(children(&conn, None), expected);
        let positions: Vec<f64> = list(&conn).unwrap().iter().map(|p| p.position).collect();
        assert!(positions.windows(2).all(|w| w[1] - w[0] >= 1e-6));
    }

    #[test]
    fn reindex_rebuilds_an_empty_index_from_files() {
        let (conn, dir) = setup();
        let a = create(&conn, dir.path(), None).unwrap();
        let b = create(&conn, dir.path(), Some(&a.id)).unwrap();
        rename(&conn, dir.path(), &b.id, "Child").unwrap();
        let expected = list(&conn).unwrap();

        let fresh = db::open_in_memory().unwrap();
        assert_eq!(reindex(&fresh, dir.path()).unwrap(), 2);
        assert_eq!(list(&fresh).unwrap(), expected);
    }

    #[test]
    fn reindex_drops_rows_whose_file_is_gone() {
        let (conn, dir) = setup();
        let a = create(&conn, dir.path(), None).unwrap();
        let b = create(&conn, dir.path(), None).unwrap();
        fs::remove_file(file(dir.path(), &a.id)).unwrap();

        assert_eq!(reindex(&conn, dir.path()).unwrap(), 1);
        assert_eq!(children(&conn, None), vec![b.id]);
    }

    #[test]
    fn reindex_skips_corrupt_and_tmp_files_and_keeps_them() {
        let (conn, dir) = setup();
        let good = create(&conn, dir.path(), None).unwrap();
        let pages = dir.path().join("pages");
        let corrupt = pages.join("0b6f1a52-3c4d-4e5f-8a9b-0c1d2e3f4a5b.json");
        let tmp = pages.join("1b6f1a52-3c4d-4e5f-8a9b-0c1d2e3f4a5b.json.tmp");
        let other = pages.join("notes.txt");
        fs::write(&corrupt, "{\"id\":").unwrap();
        fs::write(&tmp, "{\"id\":").unwrap();
        fs::write(&other, "hello").unwrap();

        assert_eq!(reindex(&conn, dir.path()).unwrap(), 1);
        assert_eq!(children(&conn, None), vec![good.id.clone()]);
        for path in [&corrupt, &tmp, &other, &file(dir.path(), &good.id)] {
            assert!(path.exists(), "{path:?} was removed");
        }
        assert_eq!(fs::read(&corrupt).unwrap(), b"{\"id\":");
    }

    #[test]
    fn list_excludes_trashed_pages() {
        let (conn, dir) = setup();
        let a = create(&conn, dir.path(), None).unwrap();
        let b = create(&conn, dir.path(), None).unwrap();
        let mut trashed = get(dir.path(), &a.id).unwrap();
        trashed.trashed_at = Some(1);
        store::write(dir.path(), &trashed).unwrap();

        reindex(&conn, dir.path()).unwrap();
        assert_eq!(children(&conn, None), vec![b.id]);
    }

    /// Three top-level pages 1e-7 apart, so inserting between the last two must renumber.
    fn crowded(conn: &Connection, root: &Path) -> Vec<String> {
        let mut ids = Vec::new();
        for n in 0..3 {
            let mut page = create(conn, root, None).unwrap();
            page.position = 1.0 + n as f64 * 1e-7;
            store::write(root, &page).unwrap();
            ids.push(page.id);
        }
        reindex(conn, root).unwrap();
        ids
    }

    #[test]
    fn a_failed_renumber_keeps_the_sibling_order() {
        // Whichever sibling file cannot be read, the pages that remain keep their order.
        for broken in 0..3 {
            let (conn, dir) = setup();
            let ids = crowded(&conn, dir.path());
            let x = create(&conn, dir.path(), None).unwrap().id;
            fs::remove_file(file(dir.path(), &ids[broken])).unwrap();

            assert!(move_to(&conn, dir.path(), &x, None, Some(&ids[2])).is_err());
            let order: Vec<String> = children(&conn, None)
                .into_iter()
                .filter(|id| *id != x)
                .collect();
            assert_eq!(order, ids, "sibling {broken} unreadable");
        }
    }

    #[test]
    fn renumbering_places_the_moved_page_before_its_target() {
        let (conn, dir) = setup();
        let ids = crowded(&conn, dir.path());
        let x = create(&conn, dir.path(), None).unwrap().id;

        move_to(&conn, dir.path(), &x, None, Some(&ids[2])).unwrap();
        let expected = vec![ids[0].clone(), ids[1].clone(), x, ids[2].clone()];
        assert_eq!(children(&conn, None), expected);
    }

    #[test]
    fn a_page_of_an_unknown_kind_is_listed_and_keeps_its_kind() {
        let (conn, dir) = setup();
        let a = create(&conn, dir.path(), None).unwrap();
        let path = file(dir.path(), &a.id);
        let raw = fs::read_to_string(&path).unwrap();
        fs::write(
            &path,
            raw.replace("\"kind\": \"page\"", "\"kind\": \"whiteboard\""),
        )
        .unwrap();

        assert_eq!(reindex(&conn, dir.path()).unwrap(), 1);
        assert_eq!(children(&conn, None), vec![a.id.clone()]);
        rename(&conn, dir.path(), &a.id, "Board").unwrap();
        assert!(
            fs::read_to_string(&path)
                .unwrap()
                .contains("\"kind\": \"whiteboard\"")
        );
    }

    #[test]
    fn a_page_can_be_moved_next_to_an_orphan_shown_at_the_top_level() {
        let (conn, dir) = setup();
        let a = create(&conn, dir.path(), None).unwrap().id;
        let mut orphan = create(&conn, dir.path(), None).unwrap();
        orphan.parent_id = Some("0b6f1a52-3c4d-4e5f-8a9b-0c1d2e3f4a5b".into());
        store::write(dir.path(), &orphan).unwrap();
        reindex(&conn, dir.path()).unwrap();
        let b = create(&conn, dir.path(), None).unwrap();
        assert!(b.position > orphan.position);

        move_to(&conn, dir.path(), &b.id, None, Some(&orphan.id)).unwrap();
        let top: Vec<String> = repository::siblings(&conn, None)
            .unwrap()
            .into_iter()
            .map(|p| p.id)
            .collect();
        assert_eq!(top, vec![a, b.id, orphan.id]);
    }
}
