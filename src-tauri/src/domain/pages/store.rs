//! Page files under `<root>/pages/<id>.json`, where `root` is a workspace folder
//! (`workspaces::store::dir_of`). Owns the file layout; no SQL, no `tauri`.

use crate::domain::pages::model::{Page, is_valid_id};
use crate::domain::storage::tracker;
use crate::shared::error::{AppError, AppResult};
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

fn pages_dir(root: &Path) -> PathBuf {
    root.join("pages")
}

fn page_path(root: &Path, id: &str) -> AppResult<PathBuf> {
    if !is_valid_id(id) {
        return Err(AppError::InvalidInput(format!("not a page id: {id}")));
    }
    Ok(pages_dir(root).join(format!("{id}.json")))
}

/// Creates `root` and `pages/` when absent. `root` is one workspace's folder.
pub fn init(root: &Path) -> AppResult<()> {
    tracker::refuse_if_away(root)?;
    fs::create_dir_all(pages_dir(root))?;
    Ok(())
}

/// Atomic: writes `<id>.json.tmp`, fsyncs, then renames over the final name, so a crash
/// never leaves a truncated page file.
pub fn write(root: &Path, page: &Page) -> AppResult<()> {
    let path = page_path(root, &page.id)?;
    let tmp = path.with_extension("json.tmp");
    // Pretty-printed so iCloud conflict copies can be diffed by a person.
    let bytes = serde_json::to_vec_pretty(page).map_err(io::Error::from)?;
    // Behind a save that is still parked, so the replay cannot put older text over this one.
    if tracker::waiting(&path) && tracker::park(&path, &bytes) {
        return Ok(());
    }
    let written = fs::File::create(&tmp).and_then(|mut file| {
        file.write_all(&bytes)?;
        file.sync_all()?;
        fs::rename(&tmp, &path)
    });
    match written {
        Ok(()) => tracker::own_write(&path),
        // The iCloud folder is away: the save waits on this Mac until it is back.
        Err(_) if tracker::park(&path, &bytes) => {}
        Err(e) => return Err(e.into()),
    }
    Ok(())
}

/// `read` for a change that will be written back. See `Tracker::noticed`.
pub fn read_for_update(root: &Path, id: &str, now_ms: u64) -> AppResult<Page> {
    let path = page_path(root, id)?;
    tracker::with(|t| t.noticed(&path, now_ms));
    read(root, id)
}

/// The ids of every `<uuid>.json` in the folder, readable or not.
pub fn ids_on_disk(root: &Path) -> AppResult<Vec<String>> {
    let mut ids = Vec::new();
    for entry in fs::read_dir(pages_dir(root))? {
        let name = entry?.file_name();
        if let Some(id) = name
            .to_string_lossy()
            .strip_suffix(".json")
            .filter(|id| is_valid_id(id))
        {
            ids.push(id.to_owned());
        }
    }
    Ok(ids)
}

pub fn read(root: &Path, id: &str) -> AppResult<Page> {
    let path = page_path(root, id)?;
    // A save that is still waiting for the iCloud folder is the page's latest version.
    let bytes = match tracker::offline(&path).map_or_else(|| fs::read(&path), Ok) {
        Ok(bytes) => bytes,
        Err(e) if e.kind() == io::ErrorKind::NotFound => {
            return Err(AppError::NotFound(format!("page {id}")));
        }
        Err(e) => return Err(e.into()),
    };
    let page: Page = serde_json::from_slice(&bytes).map_err(io::Error::from)?;
    if page.id != id {
        let msg = format!("page file {id}.json holds id {}", page.id);
        return Err(io::Error::new(io::ErrorKind::InvalidData, msg).into());
    }
    Ok(page)
}

/// Deletes one page file. A file that is already gone is fine.
pub fn remove(root: &Path, id: &str) -> AppResult<()> {
    let path = page_path(root, id)?;
    match fs::remove_file(&path) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e.into()),
        _ => {
            tracker::own_remove(&path);
            Ok(())
        }
    }
}

/// Every readable page. A file that is not `<uuid>.json` or does not parse is skipped with a
/// warning and left on disk: it may be half-synced, or written by a version we cannot read.
pub fn read_all(root: &Path) -> AppResult<Vec<Page>> {
    let mut pages = Vec::new();
    for entry in fs::read_dir(pages_dir(root))? {
        let name = entry?.file_name();
        let name = name.to_string_lossy();
        let Some(id) = name.strip_suffix(".json").filter(|id| is_valid_id(id)) else {
            log::warn!("skipping {name}: not a page file");
            continue;
        };
        match read(root, id) {
            Ok(page) => pages.push(page),
            Err(e) => log::warn!("skipping {name}: {e}"),
        }
    }
    Ok(pages)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::pages::model::{Page, PageKind};
    use crate::shared::error::AppError;
    use serde_json::{Value, json};
    use std::fs;

    const ID: &str = "0b6f1a52-3c4d-4e5f-8a9b-0c1d2e3f4a5b";

    fn page(id: &str) -> Page {
        Page {
            id: id.into(),
            parent_id: Some("11111111-2222-4333-8444-555555555555".into()),
            title: "Hello".into(),
            icon: Some("🍚".into()),
            kind: PageKind::Page,
            position: 2.5,
            created_at: 1_700_000_000_000,
            updated_at: 1_700_000_000_001,
            trashed_at: None,
            cover: None,
            tags: Vec::new(),
            database: None,
            properties: serde_json::Map::new(),
            content: json!([{ "type": "paragraph" }]),
            extra: serde_json::Map::new(),
        }
    }

    fn root() -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        init(dir.path()).unwrap();
        dir
    }

    #[test]
    fn write_then_read_round_trips() {
        let dir = root();
        let p = page(ID);
        write(dir.path(), &p).unwrap();
        assert_eq!(read(dir.path(), ID).unwrap(), p);
    }

    #[test]
    fn unknown_fields_survive_a_rewrite() {
        let dir = root();
        let path = dir.path().join("pages").join(format!("{ID}.json"));
        let raw = json!({
            "id": ID, "parentId": null, "title": "Old", "icon": null, "kind": "page",
            "position": 1.0, "createdAt": 1, "updatedAt": 2, "trashedAt": null, "content": [],
            "tags": ["a"], "schema": { "x": 1 }
        });
        fs::write(&path, raw.to_string()).unwrap();

        let mut p = read(dir.path(), ID).unwrap();
        p.title = "New".into();
        write(dir.path(), &p).unwrap();

        let after: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        assert_eq!(after["title"], "New");
        assert_eq!(after["tags"], json!(["a"]));
        assert_eq!(after["schema"], json!({ "x": 1 }));
    }

    #[test]
    fn read_missing_page_is_not_found() {
        let dir = root();
        assert!(matches!(read(dir.path(), ID), Err(AppError::NotFound(_))));
    }

    #[test]
    fn write_leaves_no_tmp_file_and_replaces_whole_file() {
        let dir = root();
        let mut p = page(ID);
        p.content = json!(vec!["x".repeat(100); 200]);
        write(dir.path(), &p).unwrap();
        p.content = json!([]);
        write(dir.path(), &p).unwrap();

        assert_eq!(read(dir.path(), ID).unwrap(), p);
        let names: Vec<String> = fs::read_dir(dir.path().join("pages"))
            .unwrap()
            .map(|e| e.unwrap().file_name().into_string().unwrap())
            .collect();
        assert_eq!(names, vec![format!("{ID}.json")]);
    }

    #[test]
    fn rejects_ids_that_are_not_uuids() {
        let dir = root();
        fs::write(dir.path().join("x.json"), "{}").unwrap();
        assert!(matches!(
            read(dir.path(), "../x"),
            Err(AppError::InvalidInput(_))
        ));
        assert!(matches!(
            write(dir.path(), &page("../x")),
            Err(AppError::InvalidInput(_))
        ));
        assert_eq!(fs::read(dir.path().join("x.json")).unwrap(), b"{}");
        assert_eq!(fs::read_dir(dir.path().join("pages")).unwrap().count(), 0);
    }

    #[test]
    fn init_is_idempotent_and_keeps_existing_pages() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("ws");
        init(&root).unwrap();
        write(&root, &page(ID)).unwrap();
        init(&root).unwrap();

        assert_eq!(read_all(&root).unwrap().len(), 1);
    }

    #[test]
    fn serializes_page_as_camel_case_json() {
        let v = serde_json::to_value(page(ID)).unwrap();
        assert_eq!(v["parentId"], "11111111-2222-4333-8444-555555555555");
        assert_eq!(v["kind"], "page");
        assert_eq!(v["createdAt"], 1_700_000_000_000_i64);
    }
}
