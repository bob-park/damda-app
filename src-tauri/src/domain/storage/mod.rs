//! Storage: where the notes folder is (this Mac, or iCloud Drive) and moving it there.

pub mod commands;
pub mod location;
pub mod model;
pub mod tracker;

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

/// Stops using iCloud Drive: the notes are copied back to this Mac and the app uses that copy.
/// The iCloud folder is left as it is (other Macs may use it). A `notes` folder already here
/// is set aside first, never merged or deleted. Until the switch, a failure leaves the app on
/// iCloud. Returns the new notes folder.
pub fn move_to_local(
    conn: &Connection,
    data_dir: &Path,
    home: &Path,
    debug: bool,
    now_secs: u64,
) -> AppResult<PathBuf> {
    if mode(conn)? == Mode::Local {
        return Err(AppError::InvalidInput(
            "the notes are already on this Mac".into(),
        ));
    }
    // Without the folder there is nothing to copy, and saves may be waiting for it.
    if location::availability(home) != CloudAvailability::Available {
        return Err(AppError::InvalidInput(
            "iCloud Drive is not available".into(),
        ));
    }
    let local = notes_dir(Mode::Local, data_dir, home, debug);
    let cloud = notes_dir(Mode::Icloud, data_dir, home, debug);
    fs::metadata(&cloud)?;
    if local.exists() {
        fs::rename(
            &local,
            data_dir.join(format!("notes.before-local-{now_secs}")),
        )?;
    }
    location::copy_notes(&cloud, &local)?;
    workspaces::reindex_all(conn, &local)?;
    set_mode(conn, Mode::Local)?;
    Ok(local)
}

/// Conflict copies or backups, newest first. Empty while the notes are on this Mac only.
pub fn versions(kind: tracker::Kind) -> Vec<tracker::Version> {
    tracker::with(|t| t.versions(kind)).unwrap_or_default()
}

/// Puts a stored version back as the page (the current one becomes a backup) and reindexes.
pub fn restore_version(
    conn: &Connection,
    notes: &Path,
    kind: tracker::Kind,
    ws_id: &str,
    page_id: &str,
    at: u64,
    now_ms: u64,
) -> AppResult<()> {
    tracker::with(|t| t.restore(kind, ws_id, page_id, at, now_ms))
        .ok_or_else(|| AppError::InvalidInput("the notes are not in iCloud".into()))??;
    workspaces::reindex_all(conn, notes)
}

/// Drops a conflict copy: the page stays as it is.
pub fn discard_conflict(ws_id: &str, page_id: &str, at: u64, now_ms: u64) -> AppResult<()> {
    tracker::with(|t| t.discard_conflict(ws_id, page_id, at, now_ms))
        .ok_or_else(|| AppError::InvalidInput("the notes are not in iCloud".into()))??;
    Ok(())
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

    #[test]
    fn moving_back_copies_the_icloud_notes_here_and_leaves_icloud_alone() {
        let (_dir, conn, data, home) = setup();
        let cloud = move_to_icloud(&conn, &data, &home, true, 42).unwrap();
        // Written while in iCloud, and a stale local folder left by an earlier version.
        std::fs::write(cloud.join("later.txt"), "x").unwrap();
        std::fs::create_dir_all(data.join("notes")).unwrap();
        std::fs::write(data.join("notes/stale.txt"), "old").unwrap();
        let before = workspaces::list(&conn).unwrap();

        let local = move_to_local(&conn, &data, &home, true, 50).unwrap();

        assert_eq!(local, data.join("notes"));
        assert_eq!(mode(&conn).unwrap(), Mode::Local);
        assert!(local.join("later.txt").exists());
        assert!(!local.join("stale.txt").exists());
        assert!(data.join("notes.before-local-50/stale.txt").exists());
        assert!(cloud.join("format.json").exists());
        assert_eq!(workspaces::list(&conn).unwrap(), before);
        // A second move back has nothing to do.
        assert!(move_to_local(&conn, &data, &home, true, 51).is_err());
    }

    #[test]
    fn moving_back_without_the_icloud_folder_changes_nothing() {
        let (_dir, conn, data, home) = setup();
        move_to_icloud(&conn, &data, &home, true, 42).unwrap();
        std::fs::remove_dir_all(home.join("Library")).unwrap();

        assert!(move_to_local(&conn, &data, &home, true, 50).is_err());

        assert_eq!(mode(&conn).unwrap(), Mode::Icloud);
        assert!(!data.join("notes").exists());
    }

    /// The only test that uses the app-wide tracker (others would race for it).
    #[test]
    fn page_saves_survive_the_icloud_folder_going_away_and_coming_back() {
        use crate::domain::pages;
        let (dir, conn, data, _home) = setup();
        let notes = data.join("notes");
        let ws = workspaces::list(&conn).unwrap()[0].id.clone();
        let page = pages::create(&conn, &notes, &ws, None).unwrap();
        let other = pages::create(&conn, &notes, &ws, None).unwrap();
        tracker::activate(tracker::Tracker::start(&notes, &data.join("sync"), 1));
        let text = |s: &str| serde_json::json!([{ "type": "paragraph", "content": s }]);
        pages::save_content(&conn, &notes, &page.id, text("online")).unwrap();

        let aside = dir.path().join("away");
        std::fs::rename(&notes, &aside).unwrap();
        pages::save_content(&conn, &notes, &page.id, text("offline")).unwrap();
        pages::rename(&conn, &notes, &page.id, "Typed offline").unwrap();
        let read = pages::get(&conn, &notes, &page.id).unwrap();
        assert_eq!(
            (read.title.as_str(), &read.content),
            ("Typed offline", &text("offline"))
        );
        // A page nobody touched while away can still be read, from the last known copy.
        assert_eq!(pages::get(&conn, &notes, &other.id).unwrap().id, other.id);
        // Nothing may create a plain folder where iCloud Drive belongs: that would read as
        // "the folder is back, and it is empty".
        assert!(workspaces::create(&conn, &notes, "Made offline").is_err());
        assert!(pages::save_attachment(&conn, &notes, &page.id, "a.png", &[1, 2, 3]).is_err());
        assert!(!notes.exists());

        std::fs::rename(&aside, &notes).unwrap();
        // Typed in the seconds before the next scan: it must not be undone by the replay.
        pages::save_content(&conn, &notes, &page.id, text("offline, then more")).unwrap();
        let later = std::time::SystemTime::now() + std::time::Duration::from_secs(60);
        assert!(tracker::with(|t| t.scan(later, 2)).unwrap().is_empty());
        let file = std::fs::read_to_string(
            notes
                .join("workspaces")
                .join(&ws)
                .join("pages")
                .join(format!("{}.json", page.id)),
        )
        .unwrap();
        assert!(file.contains("Typed offline") && file.contains("offline"));
        assert_eq!(tracker::with(|t| t.problems()), Some(0));
        assert!(file.contains("offline, then more"));
        assert!(versions(tracker::Kind::Conflict).is_empty());

        // Another Mac deletes the page while this one still has unsaved typing.
        let path = notes
            .join("workspaces")
            .join(&ws)
            .join("pages")
            .join(format!("{}.json", page.id));
        std::fs::remove_file(&path).unwrap();
        assert!(!tracker::with(|t| t.scan(later, 3)).unwrap().is_empty());
        workspaces::reindex_all(&conn, &notes).unwrap();
        pages::save_content(&conn, &notes, &page.id, text("typed as it vanished")).unwrap();
        assert!(
            std::fs::read_to_string(&path)
                .unwrap()
                .contains("typed as it vanished")
        );
    }
}
