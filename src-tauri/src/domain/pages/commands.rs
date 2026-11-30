//! Thin Tauri adapters over the pages domain API.

use super::{Page, PageMeta};
use crate::app::state::AppState;
use crate::shared::error::AppResult;
use tauri::State;

#[tauri::command]
pub fn list_pages(state: State<AppState>, workspace_id: String) -> AppResult<Vec<PageMeta>> {
    super::list(&state.db.lock().unwrap(), &workspace_id)
}

#[tauri::command]
pub fn get_page(state: State<AppState>, id: String) -> AppResult<Page> {
    super::get(&state.db.lock().unwrap(), &state.notes_dir, &id)
}

#[tauri::command]
pub fn create_page(
    state: State<AppState>,
    workspace_id: String,
    parent_id: Option<String>,
) -> AppResult<Page> {
    super::create(
        &state.db.lock().unwrap(),
        &state.notes_dir,
        &workspace_id,
        parent_id.as_deref(),
    )
}

#[tauri::command]
pub fn rename_page(state: State<AppState>, id: String, title: String) -> AppResult<PageMeta> {
    super::rename(&state.db.lock().unwrap(), &state.notes_dir, &id, &title)
}

#[tauri::command]
pub fn set_page_icon(
    state: State<AppState>,
    id: String,
    icon: Option<String>,
) -> AppResult<PageMeta> {
    super::set_icon(
        &state.db.lock().unwrap(),
        &state.notes_dir,
        &id,
        icon.as_deref(),
    )
}

#[tauri::command]
pub fn save_page_content(
    state: State<AppState>,
    id: String,
    content: serde_json::Value,
) -> AppResult<PageMeta> {
    super::save_content(&state.db.lock().unwrap(), &state.notes_dir, &id, content)
}

#[tauri::command]
pub fn move_page(
    state: State<AppState>,
    id: String,
    parent_id: Option<String>,
    before_id: Option<String>,
) -> AppResult<PageMeta> {
    super::move_to(
        &state.db.lock().unwrap(),
        &state.notes_dir,
        &id,
        parent_id.as_deref(),
        before_id.as_deref(),
    )
}

#[tauri::command]
pub fn trash_page(state: State<AppState>, id: String) -> AppResult<Vec<String>> {
    super::trash(&state.db.lock().unwrap(), &state.notes_dir, &id)
}

#[tauri::command]
pub fn restore_page(state: State<AppState>, id: String) -> AppResult<Vec<String>> {
    super::restore(&state.db.lock().unwrap(), &state.notes_dir, &id)
}

#[tauri::command]
pub fn list_trash(state: State<AppState>, workspace_id: String) -> AppResult<Vec<PageMeta>> {
    super::list_trash(&state.db.lock().unwrap(), &workspace_id)
}

#[tauri::command]
pub fn purge_page(state: State<AppState>, id: String) -> AppResult<Vec<String>> {
    super::purge(&state.db.lock().unwrap(), &state.notes_dir, &id)
}
