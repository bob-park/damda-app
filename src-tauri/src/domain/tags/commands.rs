//! Thin Tauri adapters over the tags domain API.

use super::Tag;
use crate::app::state::AppState;
use crate::domain::pages::PageMeta;
use crate::shared::error::AppResult;
use tauri::State;

#[tauri::command]
pub fn list_tags(state: State<AppState>, workspace_id: String) -> AppResult<Vec<Tag>> {
    super::list(&state.db.lock().unwrap(), &workspace_id)
}

#[tauri::command]
pub fn create_tag(state: State<AppState>, workspace_id: String, name: String) -> AppResult<Tag> {
    super::create(
        &state.db.lock().unwrap(),
        &state.notes_dir,
        &workspace_id,
        &name,
    )
}

#[tauri::command]
pub fn update_tag(
    state: State<AppState>,
    id: String,
    name: Option<String>,
    color: Option<String>,
) -> AppResult<Tag> {
    super::update(
        &state.db.lock().unwrap(),
        &state.notes_dir,
        &id,
        name.as_deref(),
        color.as_deref(),
    )
}

#[tauri::command]
pub fn delete_tag(state: State<AppState>, id: String) -> AppResult<()> {
    super::delete(&state.db.lock().unwrap(), &state.notes_dir, &id)
}

#[tauri::command]
pub fn set_page_tags(
    state: State<AppState>,
    page_id: String,
    tag_ids: Vec<String>,
) -> AppResult<PageMeta> {
    super::set_page_tags(
        &state.db.lock().unwrap(),
        &state.notes_dir,
        &page_id,
        &tag_ids,
    )
}
