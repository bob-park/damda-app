//! `<workspace>/tags.json`, the truth for a workspace's tag list. No SQL, no `tauri`.

use crate::domain::tags::model::TagFile;
use crate::shared::error::AppResult;
use std::fs;
use std::io::{self, Write};
use std::path::Path;

/// The tag list of a workspace; a missing file is an empty list.
pub fn read(ws_dir: &Path) -> AppResult<TagFile> {
    match fs::read(ws_dir.join("tags.json")) {
        Ok(bytes) => Ok(serde_json::from_slice(&bytes).map_err(io::Error::from)?),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(TagFile::default()),
        Err(e) => Err(e.into()),
    }
}

/// Atomic: temp file, fsync, rename.
pub fn write(ws_dir: &Path, file: &TagFile) -> AppResult<()> {
    let path = ws_dir.join("tags.json");
    crate::domain::storage::tracker::refuse_if_away(&path)?;
    let tmp = ws_dir.join("tags.json.tmp");
    let bytes = serde_json::to_vec_pretty(file).map_err(io::Error::from)?;
    let mut out = fs::File::create(&tmp)?;
    out.write_all(&bytes)?;
    out.sync_all()?;
    fs::rename(&tmp, &path)?;
    crate::domain::storage::tracker::own_write(&path);
    Ok(())
}
