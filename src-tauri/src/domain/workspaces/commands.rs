//! Thin Tauri adapters over the workspaces domain API.

use super::Workspace;
use crate::app::state::AppState;
use crate::shared::error::AppResult;
use tauri::State;

#[tauri::command]
pub fn list_workspaces(state: State<AppState>) -> AppResult<Vec<Workspace>> {
    super::list(&state.db.lock().unwrap())
}

#[tauri::command]
pub fn create_workspace(state: State<AppState>, name: String) -> AppResult<Workspace> {
    super::create(&state.db.lock().unwrap(), &state.notes_dir, &name)
}

#[tauri::command]
pub fn rename_workspace(state: State<AppState>, id: String, name: String) -> AppResult<Workspace> {
    super::rename(&state.db.lock().unwrap(), &state.notes_dir, &id, &name)
}

#[tauri::command]
pub fn delete_workspace(state: State<AppState>, id: String) -> AppResult<()> {
    super::delete(&state.db.lock().unwrap(), &state.notes_dir, &id)
}
