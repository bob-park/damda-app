//! The notes folder layout (format 2): `format.json` and `workspaces/<id>/{workspace.json,pages/,…}`.
//! Owns the move from the single-folder layout of format 1. No SQL, no `tauri`.

use crate::domain::pages::model::is_valid_id;
use crate::domain::workspaces::model::Workspace;
use crate::shared::error::{AppError, AppResult};
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

/// The layout this version reads and writes.
const FORMAT_VERSION: i64 = 2;

fn workspaces_dir(notes_dir: &Path) -> PathBuf {
    notes_dir.join("workspaces")
}

/// The folder of one workspace. The id becomes a path segment, so it must be a uuid.
pub fn dir_of(notes_dir: &Path, ws_id: &str) -> AppResult<PathBuf> {
    if !is_valid_id(ws_id) {
        return Err(AppError::InvalidInput(format!(
            "not a workspace id: {ws_id}"
        )));
    }
    Ok(workspaces_dir(notes_dir).join(ws_id))
}

/// Writes `bytes` to `path` through a temp file, fsync and rename.
fn write_atomic(path: &Path, bytes: &[u8]) -> AppResult<()> {
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(".tmp");
    let mut file = fs::File::create(&tmp)?;
    file.write_all(bytes)?;
    file.sync_all()?;
    fs::rename(&tmp, path)?;
    Ok(())
}

fn format_version(notes_dir: &Path) -> AppResult<Option<i64>> {
    let bytes = match fs::read(notes_dir.join("format.json")) {
        Ok(bytes) => bytes,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e.into()),
    };
    let value: serde_json::Value = serde_json::from_slice(&bytes).map_err(io::Error::from)?;
    Ok(value["version"].as_i64())
}

/// Brings the notes folder to the current layout. Safe to call on every start:
/// creates what is missing, moves a format-1 folder into a workspace, and makes sure
/// at least one workspace exists (named `default_name` when it has to be created).
///
/// Nothing is deleted. Every step can be repeated, so a crash at any point is finished
/// by the next start; `format.json` is rewritten last.
pub fn init(notes_dir: &Path, default_name: &str) -> AppResult<()> {
    fs::create_dir_all(notes_dir)?;
    let found = format_version(notes_dir)?;
    if let Some(found) = found.filter(|v| *v > FORMAT_VERSION) {
        // A newer app owns this folder; rearranging it could lose that version's data.
        return Err(AppError::SchemaTooNew {
            found,
            supported: FORMAT_VERSION,
        });
    }
    fs::create_dir_all(workspaces_dir(notes_dir))?;

    let mut workspaces = read_all(notes_dir)?;
    if workspaces.is_empty() {
        let ws = Workspace {
            id: uuid::Uuid::new_v4().hyphenated().to_string(),
            name: default_name.to_string(),
            icon: None,
            position: 1.0,
            created_at: SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map_or(0, |d| d.as_millis() as i64),
            extra: serde_json::Map::new(),
        };
        write(notes_dir, &ws)?;
        workspaces.push(ws);
    }

    // Format 1 kept every page in `<notes_dir>/pages`.
    let legacy = notes_dir.join("pages");
    if legacy.is_dir() {
        let target = dir_of(notes_dir, &workspaces[0].id)?.join("pages");
        for entry in fs::read_dir(&legacy)? {
            let entry = entry?;
            let to = target.join(entry.file_name());
            if to.exists() {
                log::warn!(
                    "not moving {:?}: the workspace already has it",
                    entry.file_name()
                );
                continue;
            }
            fs::rename(entry.path(), to)?;
        }
        // Only goes away when everything moved; `remove_dir` refuses a non-empty folder.
        let _ = fs::remove_dir(&legacy);
    }

    if found != Some(FORMAT_VERSION) {
        let format = format!("{{\"version\":{FORMAT_VERSION}}}\n");
        write_atomic(&notes_dir.join("format.json"), format.as_bytes())?;
    }
    Ok(())
}

/// Every readable workspace, by position. A folder that is not `<uuid>/workspace.json`, or
/// whose file does not parse, is skipped with a warning and left on disk.
pub fn read_all(notes_dir: &Path) -> AppResult<Vec<Workspace>> {
    let mut out: Vec<Workspace> = Vec::new();
    let entries = match fs::read_dir(workspaces_dir(notes_dir)) {
        Ok(entries) => entries,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(out),
        Err(e) => return Err(e.into()),
    };
    for entry in entries {
        let entry = entry?;
        let name = entry.file_name().to_string_lossy().into_owned();
        if !is_valid_id(&name) {
            log::warn!("skipping {name}: not a workspace folder");
            continue;
        }
        let parsed = fs::read(entry.path().join("workspace.json"))
            .map_err(AppError::from)
            .and_then(|b| Ok(serde_json::from_slice::<Workspace>(&b).map_err(io::Error::from)?));
        match parsed {
            Ok(ws) if ws.id == name => out.push(ws),
            Ok(ws) => log::warn!("skipping {name}: workspace.json holds id {}", ws.id),
            Err(e) => log::warn!("skipping {name}: {e}"),
        }
    }
    out.sort_by(|a, b| a.position.total_cmp(&b.position).then(a.id.cmp(&b.id)));
    Ok(out)
}

/// Creates the workspace folder (with `pages/`) if needed and writes `workspace.json` atomically.
pub fn write(notes_dir: &Path, ws: &Workspace) -> AppResult<()> {
    let dir = dir_of(notes_dir, &ws.id)?;
    crate::domain::storage::tracker::refuse_if_away(&dir)?;
    fs::create_dir_all(dir.join("pages"))?;
    let bytes = serde_json::to_vec_pretty(ws).map_err(io::Error::from)?;
    write_atomic(&dir.join("workspace.json"), &bytes)?;
    crate::domain::storage::tracker::own_write(&dir.join("workspace.json"));
    Ok(())
}

/// Removes a workspace whose `pages/` and `attachments/` hold no file at all. A workspace with
/// notes is never removed here.
pub fn remove_empty(notes_dir: &Path, ws_id: &str) -> AppResult<()> {
    let dir = dir_of(notes_dir, ws_id)?;
    // Anything at all counts: a page iCloud has not downloaded yet is a placeholder under
    // another name, and an attachment may be the only copy of a file.
    let holds_anything = |sub: &str| -> AppResult<bool> {
        fn any_file(path: &Path) -> io::Result<bool> {
            for entry in fs::read_dir(path)? {
                let entry = entry?;
                if !entry.file_type()?.is_dir() || any_file(&entry.path())? {
                    return Ok(true);
                }
            }
            Ok(false)
        }
        match any_file(&dir.join(sub)) {
            Ok(found) => Ok(found),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(false),
            Err(e) => Err(e.into()),
        }
    };
    if holds_anything("pages")? || holds_anything("attachments")? {
        return Err(AppError::InvalidInput(
            "the workspace still has pages".into(),
        ));
    }
    fs::remove_dir_all(dir)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::pages;
    use crate::shared::error::AppError;
    use serde_json::{Value, json};
    use std::fs;

    const P1: &str = "0b6f1a52-3c4d-4e5f-8a9b-0c1d2e3f4a5b";
    const P2: &str = "1b6f1a52-3c4d-4e5f-8a9b-0c1d2e3f4a5b";
    const P3: &str = "2b6f1a52-3c4d-4e5f-8a9b-0c1d2e3f4a5b";

    fn page_json(id: &str) -> String {
        json!({ "id": id, "title": id, "kind": "page", "position": 1.0,
                "createdAt": 1, "updatedAt": 2, "content": [] })
        .to_string()
    }

    /// A notes folder as Plan 1 wrote it.
    fn v1(ids: &[&str]) -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        fs::create_dir_all(dir.path().join("pages")).unwrap();
        fs::write(dir.path().join("format.json"), "{\"version\":1}\n").unwrap();
        for id in ids {
            fs::write(
                dir.path().join("pages").join(format!("{id}.json")),
                page_json(id),
            )
            .unwrap();
        }
        dir
    }

    fn format(root: &Path) -> Value {
        serde_json::from_slice(&fs::read(root.join("format.json")).unwrap()).unwrap()
    }

    #[test]
    fn init_on_an_empty_folder_creates_one_workspace_and_format_2() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("notes");
        init(&root, "Personal").unwrap();

        let all = read_all(&root).unwrap();
        assert_eq!(all.len(), 1);
        assert_eq!(all[0].name, "Personal");
        assert!(dir_of(&root, &all[0].id).unwrap().join("pages").is_dir());
        assert_eq!(format(&root), json!({ "version": 2 }));
    }

    #[test]
    fn init_is_idempotent() {
        let dir = tempfile::tempdir().unwrap();
        init(dir.path(), "Personal").unwrap();
        let first = read_all(dir.path()).unwrap();
        init(dir.path(), "Other").unwrap();
        assert_eq!(read_all(dir.path()).unwrap(), first);
    }

    #[test]
    fn migrates_v1_pages_into_a_default_workspace() {
        let dir = v1(&[P1, P2, P3]);
        fs::write(dir.path().join("pages/half.json.tmp"), "{").unwrap();
        fs::write(dir.path().join("pages/notes.txt"), "keep me").unwrap();

        init(dir.path(), "Personal").unwrap();

        let all = read_all(dir.path()).unwrap();
        assert_eq!(all.len(), 1);
        let ws = dir_of(dir.path(), &all[0].id).unwrap();
        let mut ids: Vec<String> = pages::store::read_all(&ws)
            .unwrap()
            .into_iter()
            .map(|p| p.id)
            .collect();
        ids.sort();
        assert_eq!(ids, vec![P1, P2, P3]);
        // Nothing is thrown away, not even files we do not understand.
        assert_eq!(fs::read(ws.join("pages/notes.txt")).unwrap(), b"keep me");
        assert!(ws.join("pages/half.json.tmp").exists());
        assert!(!dir.path().join("pages").exists());
        assert_eq!(format(dir.path()), json!({ "version": 2 }));
    }

    #[test]
    fn resumes_a_migration_that_stopped_half_way() {
        let dir = v1(&[P2, P3]);
        // The crash happened after the workspace was created and one page had moved.
        let ws = Workspace {
            id: "9b6f1a52-3c4d-4e5f-8a9b-0c1d2e3f4a5b".into(),
            name: "Personal".into(),
            icon: None,
            position: 1.0,
            created_at: 1,
            extra: serde_json::Map::new(),
        };
        write(dir.path(), &ws).unwrap();
        let ws_dir = dir_of(dir.path(), &ws.id).unwrap();
        fs::write(ws_dir.join(format!("pages/{P1}.json")), page_json(P1)).unwrap();

        init(dir.path(), "Ignored").unwrap();

        assert_eq!(read_all(dir.path()).unwrap(), vec![ws]);
        assert_eq!(pages::store::read_all(&ws_dir).unwrap().len(), 3);
        assert_eq!(format(dir.path()), json!({ "version": 2 }));
    }

    #[test]
    fn a_page_that_cannot_move_stays_where_it_is() {
        let dir = v1(&[P1]);
        init(dir.path(), "Personal").unwrap();
        // The same id shows up again at the root (restored from a backup, say).
        fs::create_dir_all(dir.path().join("pages")).unwrap();
        fs::write(dir.path().join(format!("pages/{P1}.json")), "OTHER").unwrap();

        init(dir.path(), "Personal").unwrap();

        assert_eq!(
            fs::read(dir.path().join(format!("pages/{P1}.json"))).unwrap(),
            b"OTHER"
        );
        let ws = dir_of(dir.path(), &read_all(dir.path()).unwrap()[0].id).unwrap();
        assert_eq!(pages::store::read(&ws, P1).unwrap().title, P1);
    }

    #[test]
    fn refuses_a_newer_format() {
        let dir = v1(&[P1]);
        fs::write(dir.path().join("format.json"), "{\"version\":3}").unwrap();

        let err = init(dir.path(), "Personal").unwrap_err();
        assert!(
            matches!(
                err,
                AppError::SchemaTooNew {
                    found: 3,
                    supported: 2
                }
            ),
            "{err:?}"
        );
        assert!(dir.path().join(format!("pages/{P1}.json")).exists());
        assert!(!dir.path().join("workspaces").exists());
    }

    #[test]
    fn unknown_workspace_fields_survive_a_rewrite() {
        let dir = tempfile::tempdir().unwrap();
        init(dir.path(), "Personal").unwrap();
        let mut ws = read_all(dir.path()).unwrap().remove(0);
        let path = dir_of(dir.path(), &ws.id).unwrap().join("workspace.json");
        let mut raw: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        raw["sync"] = json!({ "mode": "icloud" });
        fs::write(&path, raw.to_string()).unwrap();

        ws = read_all(dir.path()).unwrap().remove(0);
        ws.name = "Work".into();
        write(dir.path(), &ws).unwrap();

        let after: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        assert_eq!(after["name"], "Work");
        assert_eq!(after["sync"], json!({ "mode": "icloud" }));
    }

    #[test]
    fn remove_empty_refuses_a_workspace_with_pages() {
        let dir = v1(&[P1]);
        init(dir.path(), "Personal").unwrap();
        let id = read_all(dir.path()).unwrap()[0].id.clone();

        assert!(matches!(
            remove_empty(dir.path(), &id),
            Err(AppError::InvalidInput(_))
        ));
        assert!(
            dir_of(dir.path(), &id)
                .unwrap()
                .join(format!("pages/{P1}.json"))
                .exists()
        );

        fs::remove_file(
            dir_of(dir.path(), &id)
                .unwrap()
                .join(format!("pages/{P1}.json")),
        )
        .unwrap();
        remove_empty(dir.path(), &id).unwrap();
        assert!(read_all(dir.path()).unwrap().is_empty());
    }

    #[test]
    fn dir_rejects_ids_that_are_not_uuids() {
        let dir = tempfile::tempdir().unwrap();
        for id in ["..", "../x", "a/b", ""] {
            assert!(
                matches!(dir_of(dir.path(), id), Err(AppError::InvalidInput(_))),
                "{id}"
            );
        }
    }

    #[test]
    fn remove_empty_refuses_anything_left_in_pages_or_attachments() {
        let dir = tempfile::tempdir().unwrap();
        init(dir.path(), "Personal").unwrap();
        let id = read_all(dir.path()).unwrap()[0].id.clone();
        let ws = dir_of(dir.path(), &id).unwrap();

        // A page iCloud has not downloaded yet is a placeholder with another name.
        fs::write(
            ws.join("pages/.0b6f1a52-3c4d-4e5f-8a9b-0c1d2e3f4a5b.json.icloud"),
            "",
        )
        .unwrap();
        assert!(matches!(
            remove_empty(dir.path(), &id),
            Err(AppError::InvalidInput(_))
        ));
        fs::remove_file(ws.join("pages/.0b6f1a52-3c4d-4e5f-8a9b-0c1d2e3f4a5b.json.icloud"))
            .unwrap();

        fs::create_dir_all(ws.join("attachments/p")).unwrap();
        fs::write(ws.join("attachments/p/x.png"), "png").unwrap();
        assert!(matches!(
            remove_empty(dir.path(), &id),
            Err(AppError::InvalidInput(_))
        ));
        assert!(ws.join("attachments/p/x.png").exists());

        fs::remove_file(ws.join("attachments/p/x.png")).unwrap();
        remove_empty(dir.path(), &id).unwrap();
        assert!(!ws.exists());
    }
}
