//! Thin Tauri adapters over the storage domain API.

use super::{CloudAvailability, Mode, StorageStatus, location};
use crate::app::state::AppState;
use crate::shared::error::{AppError, AppResult};
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};
use tauri::{AppHandle, Emitter, Manager, State};

pub const STORAGE_CHANGED: &str = "storage://changed";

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
    let problems = u32::from(mode == Mode::Icloud && availability != CloudAvailability::Available);
    Ok(StorageStatus {
        mode,
        availability,
        path: state.notes().to_string_lossy().into_owned(),
        problems,
    })
}

#[tauri::command]
pub fn move_to_icloud(app: AppHandle, state: State<AppState>) -> AppResult<()> {
    let data_dir = app
        .path()
        .app_data_dir()
        .map_err(|e| AppError::InvalidInput(format!("no app data folder: {e}")))?;
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    // The lock is held for the whole move, so no save lands in the folder being left.
    let conn = state.db.lock().unwrap();
    let cloud = super::move_to_icloud(&conn, &data_dir, &home(&app)?, cfg!(debug_assertions), now)?;
    // Attachments are served by the asset protocol, which only reads allowed folders.
    let _ = app.asset_protocol_scope().allow_directory(&cloud, true);
    state.set_notes(cloud);
    let _ = app.emit(STORAGE_CHANGED, ());
    Ok(())
}
