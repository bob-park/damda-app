//! Storage: where the notes folder is (this Mac, or iCloud Drive) and moving it there.

pub mod commands;
pub mod location;
pub mod model;

pub use model::{CloudAvailability, Mode, StorageStatus};

use crate::domain::{settings, workspaces};
use crate::shared::error::{AppError, AppResult};
use rusqlite::Connection;
use std::fs;
use std::path::{Path, PathBuf};

/// A missing or unknown stored value means local: the notes on this Mac must stay reachable.
pub fn mode(conn: &Connection) -> AppResult<Mode> {
    Ok(settings::value(conn, "storage")?
        .as_deref()
        .and_then(Mode::parse)
        .unwrap_or(Mode::Local))
}

pub fn set_mode(conn: &Connection, mode: Mode) -> AppResult<()> {
    settings::set_value(conn, "storage", mode.as_str())
}

/// The notes folder for a mode. `data_dir` is the app data folder.
pub fn notes_dir(mode: Mode, data_dir: &Path, home: &Path, debug: bool) -> PathBuf {
    match mode {
        Mode::Local => data_dir.join("notes"),
        Mode::Icloud => location::icloud_root(home, debug),
    }
}

/// Moves the notes into iCloud Drive: copy, switch, then set the local folder aside (it is
/// renamed, never deleted). Until the switch, a failure leaves the app on the local folder
/// and a retry finishes the copy. Returns the new notes folder.
pub fn move_to_icloud(
    conn: &Connection,
    data_dir: &Path,
    home: &Path,
    debug: bool,
    now_secs: u64,
) -> AppResult<PathBuf> {
    if mode(conn)? == Mode::Icloud {
        return Err(AppError::InvalidInput(
            "the notes are already in iCloud".into(),
        ));
    }
    if location::availability(home) != CloudAvailability::Available {
        return Err(AppError::InvalidInput(
            "iCloud Drive is not available".into(),
        ));
    }
    let local = notes_dir(Mode::Local, data_dir, home, debug);
    let cloud = notes_dir(Mode::Icloud, data_dir, home, debug);
    location::copy_notes(&local, &cloud)?;
    // Read the copy before trusting it with the switch.
    workspaces::reindex_all(conn, &cloud)?;
    set_mode(conn, Mode::Icloud)?;
    // Best effort: the notes are already in iCloud, and a leftover `notes` folder harms nothing.
    let _ = fs::rename(
        &local,
        data_dir.join(format!("notes.before-icloud-{now_secs}")),
    );
    Ok(cloud)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shared::db;

    #[test]
    fn mode_round_trips_through_settings_and_defaults_to_local() {
        let conn = db::open_in_memory().unwrap();
        assert_eq!(mode(&conn).unwrap(), Mode::Local);
        set_mode(&conn, Mode::Icloud).unwrap();
        assert_eq!(mode(&conn).unwrap(), Mode::Icloud);
        // A value from a version we do not know must not strand the notes: fall back to local.
        crate::domain::settings::set_value(&conn, "storage", "dropbox").unwrap();
        assert_eq!(mode(&conn).unwrap(), Mode::Local);
    }

    /// A home with an iCloud Drive folder, and a data dir with one workspace and one page.
    fn setup() -> (
        tempfile::TempDir,
        rusqlite::Connection,
        std::path::PathBuf,
        std::path::PathBuf,
    ) {
        let dir = tempfile::tempdir().unwrap();
        let (data, home) = (dir.path().join("data"), dir.path().join("home"));
        std::fs::create_dir_all(home.join("Library/Mobile Documents/com~apple~CloudDocs")).unwrap();
        let conn = db::open_in_memory().unwrap();
        workspaces::store::init(&data.join("notes"), "Notes").unwrap();
        workspaces::reindex_all(&conn, &data.join("notes")).unwrap();
        (dir, conn, data, home)
    }

    #[test]
    fn moving_to_icloud_switches_and_keeps_the_local_folder_aside() {
        let (_dir, conn, data, home) = setup();
        let before = workspaces::list(&conn).unwrap();

        let cloud = move_to_icloud(&conn, &data, &home, true, 42).unwrap();

        assert_eq!(cloud, location::icloud_root(&home, true));
        assert_eq!(mode(&conn).unwrap(), Mode::Icloud);
        assert_eq!(workspaces::store::read_all(&cloud).unwrap().len(), 1);
        assert_eq!(workspaces::list(&conn).unwrap(), before);
        assert!(!data.join("notes").exists());
        assert!(data.join("notes.before-icloud-42/format.json").exists());
        // A second move has nothing to do.
        assert!(move_to_icloud(&conn, &data, &home, true, 43).is_err());
    }

    #[test]
    fn a_move_that_cannot_reach_icloud_leaves_everything_local() {
        let (_dir, conn, data, home) = setup();
        std::fs::remove_dir_all(home.join("Library")).unwrap();

        assert!(move_to_icloud(&conn, &data, &home, true, 42).is_err());

        assert_eq!(mode(&conn).unwrap(), Mode::Local);
        assert!(data.join("notes/format.json").exists());
        assert!(!home.join("Library").exists());
    }
}
