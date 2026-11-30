//! Thin Tauri adapters over the storage domain API.

use super::tracker::{self, Kind, Tracker, Version};
use super::{CloudAvailability, Mode, StorageStatus, location};
use crate::app::state::AppState;
use crate::shared::error::{AppError, AppResult};
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};
use tauri::{AppHandle, Emitter, Manager, State};

/// The folder, or what needs the user's attention, changed.
pub const STORAGE_CHANGED: &str = "storage://changed";
/// Pages changed without this window doing it (payload: page ids).
pub const PAGES_CHANGED: &str = "storage://pages-changed";

pub fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as u64)
}

fn kind(raw: &str) -> AppResult<Kind> {
    match raw {
        "conflict" => Ok(Kind::Conflict),
        "backup" => Ok(Kind::Backup),
        _ => Err(AppError::InvalidInput(format!(
            "unknown version kind: {raw}"
        ))),
    }
}

fn home(app: &AppHandle) -> AppResult<PathBuf> {
    app.path()
        .home_dir()
        .map_err(|e| AppError::InvalidInput(format!("no home folder: {e}")))
}

#[tauri::command]
pub fn storage_status(app: AppHandle, state: State<AppState>) -> AppResult<StorageStatus> {
    let home = home(&app)?;
    let mode = super::mode(&state.db.lock().unwrap())?;
    // Local mode only looks whether the folder is there: the write probe can make macOS ask
    // for access, and nobody should be asked before they chose iCloud.
    let availability = match mode {
        Mode::Icloud => location::availability(&home),
        Mode::Local if location::drive_exists(&home) => CloudAvailability::Available,
        Mode::Local => CloudAvailability::NoDrive,
    };
    let problems = tracker::with(|t| t.problems()).unwrap_or(0);
    Ok(StorageStatus {
        mode,
        availability,
        path: state.notes().to_string_lossy().into_owned(),
        problems,
    })
}

/// Off the main thread: it copies every note and attachment.
#[tauri::command(async)]
pub fn move_to_icloud(app: AppHandle, state: State<AppState>) -> AppResult<()> {
    let data_dir = app
        .path()
        .app_data_dir()
        .map_err(|e| AppError::InvalidInput(format!("no app data folder: {e}")))?;
    // The lock is held for the whole move, so no save lands in the folder being left.
    let conn = state.db.lock().unwrap();
    let cloud = super::move_to_icloud(
        &conn,
        &data_dir,
        &home(&app)?,
        cfg!(debug_assertions),
        now_ms() / 1000,
    )?;
    // Attachments are served by the asset protocol, which only reads allowed folders.
    let _ = app.asset_protocol_scope().allow_directory(&cloud, true);
    tracker::activate(Tracker::start(&cloud, &data_dir.join("sync"), now_ms()));
    state.set_notes(cloud);
    let _ = app.emit(STORAGE_CHANGED, ());
    Ok(())
}

/// Off the main thread: it copies every note and attachment back.
#[tauri::command(async)]
pub fn move_to_local(app: AppHandle, state: State<AppState>) -> AppResult<()> {
    let data_dir = app
        .path()
        .app_data_dir()
        .map_err(|e| AppError::InvalidInput(format!("no app data folder: {e}")))?;
    // The lock is held for the whole move, so no save lands in the folder being left.
    let conn = state.db.lock().unwrap();
    // Saves that waited for the folder are written to it first, so the copy has them.
    tracker::with(|t| t.scan(std::time::SystemTime::now(), now_ms()));
    let local = super::move_to_local(
        &conn,
        &data_dir,
        &home(&app)?,
        cfg!(debug_assertions),
        now_ms() / 1000,
    )?;
    let _ = app.asset_protocol_scope().allow_directory(&local, true);
    tracker::deactivate();
    state.set_notes(local);
    let _ = app.emit(STORAGE_CHANGED, ());
    Ok(())
}

/// `kind` is `conflict` or `backup`.
#[tauri::command]
pub fn list_versions(kind_name: String) -> AppResult<Vec<Version>> {
    Ok(super::versions(kind(&kind_name)?))
}

#[tauri::command]
pub fn restore_version(
    app: AppHandle,
    state: State<AppState>,
    kind_name: String,
    workspace_id: String,
    page_id: String,
    at: u64,
) -> AppResult<()> {
    super::restore_version(
        &state.db.lock().unwrap(),
        &state.notes(),
        kind(&kind_name)?,
        &workspace_id,
        &page_id,
        at,
        now_ms(),
    )?;
    let _ = app.emit(PAGES_CHANGED, vec![page_id]);
    let _ = app.emit(STORAGE_CHANGED, ());
    Ok(())
}

#[tauri::command]
pub fn discard_conflict(
    app: AppHandle,
    workspace_id: String,
    page_id: String,
    at: u64,
) -> AppResult<()> {
    super::discard_conflict(&workspace_id, &page_id, at, now_ms())?;
    let _ = app.emit(STORAGE_CHANGED, ());
    Ok(())
}

/// The editor of this page now shows the file as it is.
#[tauri::command]
pub fn ack_page_change(id: String) {
    tracker::with(|t| t.ack(&id));
}
