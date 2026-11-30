//! Files attached to a page: `<workspace>/attachments/<page_id>/<uuid>.<ext>`. No SQL, no `tauri`.

use crate::domain::pages::model::is_valid_id;
use crate::shared::error::{AppError, AppResult};
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

/// Larger files are refused: they would be held in memory twice on the way in.
pub const MAX_BYTES: usize = 200 * 1024 * 1024;

pub fn check_size(len: usize) -> AppResult<()> {
    if len > MAX_BYTES {
        return Err(AppError::InvalidInput(
            "the file is larger than 200 MB".into(),
        ));
    }
    Ok(())
}

fn page_dir(ws_dir: &Path, page_id: &str) -> AppResult<PathBuf> {
    if !is_valid_id(page_id) {
        return Err(AppError::InvalidInput(format!("not a page id: {page_id}")));
    }
    Ok(ws_dir.join("attachments").join(page_id))
}

/// A stored name is `<uuid>.<ext>` with a short lowercase alphanumeric extension, nothing else.
fn is_stored_name(file: &str) -> bool {
    file.rsplit_once('.').is_some_and(|(stem, ext)| {
        is_valid_id(stem)
            && (1..=8).contains(&ext.len())
            && ext
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
    })
}

/// The extension of an uploaded file name if it is safe to keep, else `bin`. Only the
/// extension of the original name survives; the name itself never touches the disk.
fn safe_ext(name: &str) -> String {
    name.rsplit_once('.')
        .map(|(_, ext)| ext.to_ascii_lowercase())
        .filter(|ext| {
            (1..=8).contains(&ext.len()) && ext.bytes().all(|b| b.is_ascii_alphanumeric())
        })
        .unwrap_or_else(|| "bin".into())
}

/// Stores `bytes` for `page_id` and returns the stored file name.
pub fn save(ws_dir: &Path, page_id: &str, name: &str, bytes: &[u8]) -> AppResult<String> {
    check_size(bytes.len())?;
    let dir = page_dir(ws_dir, page_id)?;
    crate::domain::storage::tracker::refuse_if_away(&dir)?;
    fs::create_dir_all(&dir)?;
    let file = format!("{}.{}", uuid::Uuid::new_v4().hyphenated(), safe_ext(name));
    // Written under a temp name first, so a reader never sees half a file.
    let tmp = dir.join(format!("{file}.tmp"));
    let mut out = fs::File::create(&tmp)?;
    out.write_all(bytes)?;
    out.sync_all()?;
    fs::rename(&tmp, dir.join(&file))?;
    Ok(file)
}

/// Where a stored attachment lives. Both parts are validated, so the result is always inside
/// the page's attachment folder; it says nothing about whether the file exists.
pub fn path(ws_dir: &Path, page_id: &str, file: &str) -> AppResult<PathBuf> {
    if !is_stored_name(file) {
        return Err(AppError::InvalidInput(format!(
            "not an attachment name: {file}"
        )));
    }
    Ok(page_dir(ws_dir, page_id)?.join(file))
}

/// Deletes the attachments of a page that are not in `keep`. Nothing stored is not an error.
pub fn retain(ws_dir: &Path, page_id: &str, keep: &[String]) -> AppResult<()> {
    let entries = match fs::read_dir(page_dir(ws_dir, page_id)?) {
        Ok(entries) => entries,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(e.into()),
    };
    for entry in entries {
        let entry = entry?;
        let name = entry.file_name().to_string_lossy().into_owned();
        if is_stored_name(&name) && !keep.contains(&name) {
            fs::remove_file(entry.path())?;
        }
    }
    Ok(())
}

/// Deletes every attachment of a page. Nothing stored is not an error.
pub fn remove_all(ws_dir: &Path, page_id: &str) -> AppResult<()> {
    match fs::remove_dir_all(page_dir(ws_dir, page_id)?) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e.into()),
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shared::error::AppError;
    use std::fs;

    const PAGE: &str = "0b6f1a52-3c4d-4e5f-8a9b-0c1d2e3f4a5b";

    #[test]
    fn save_writes_under_the_page_and_keeps_a_safe_extension() {
        let dir = tempfile::tempdir().unwrap();
        for (name, ext) in [
            ("Screen Shot.PNG", "png"),
            ("x.tar.gz", "gz"),
            ("noext", "bin"),
            ("a.<script>", "bin"),
            ("report.", "bin"),
            ("../../evil.sh", "sh"),
            ("long.abcdefghi", "bin"),
        ] {
            let file = save(dir.path(), PAGE, name, b"data").unwrap();
            let (stem, got) = file.rsplit_once('.').unwrap();
            assert_eq!(got, ext, "{name}");
            assert!(crate::domain::pages::model::is_valid_id(stem), "{file}");
            let stored = dir.path().join("attachments").join(PAGE).join(&file);
            assert_eq!(fs::read(stored).unwrap(), b"data");
            assert_eq!(
                path(dir.path(), PAGE, &file).unwrap(),
                dir.path().join("attachments").join(PAGE).join(&file)
            );
        }
    }

    #[test]
    fn path_rejects_traversal_in_either_part() {
        let dir = tempfile::tempdir().unwrap();
        let ok = "1b6f1a52-3c4d-4e5f-8a9b-0c1d2e3f4a5b.png";
        for page in ["..", "../x", "a/b", "", "/etc"] {
            assert!(
                matches!(path(dir.path(), page, ok), Err(AppError::InvalidInput(_))),
                "{page}"
            );
        }
        for file in [
            "../x.png",
            "a/b.png",
            "..",
            "/etc/passwd",
            "x.png",
            ".png",
            "",
            "1b6f1a52-3c4d-4e5f-8a9b-0c1d2e3f4a5b.p/g",
        ] {
            assert!(
                matches!(path(dir.path(), PAGE, file), Err(AppError::InvalidInput(_))),
                "{file}"
            );
        }
        assert!(matches!(
            save(dir.path(), "../x", "a.png", b"x"),
            Err(AppError::InvalidInput(_))
        ));
        assert!(!dir.path().join("attachments").exists());
    }

    #[test]
    fn remove_all_is_ok_when_nothing_was_stored() {
        let dir = tempfile::tempdir().unwrap();
        remove_all(dir.path(), PAGE).unwrap();
        save(dir.path(), PAGE, "a.png", b"x").unwrap();
        remove_all(dir.path(), PAGE).unwrap();
        assert!(!dir.path().join("attachments").join(PAGE).exists());
        assert!(matches!(
            remove_all(dir.path(), ".."),
            Err(AppError::InvalidInput(_))
        ));
    }

    #[test]
    fn rejects_oversized_input() {
        let dir = tempfile::tempdir().unwrap();
        assert!(matches!(
            check_size(MAX_BYTES + 1),
            Err(AppError::InvalidInput(_))
        ));
        assert!(check_size(MAX_BYTES).is_ok());
        assert!(!dir.path().join("attachments").exists());
    }
}
