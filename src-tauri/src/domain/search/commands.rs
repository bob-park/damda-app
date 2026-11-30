//! Thin Tauri adapter over the search API.

use super::{RowTag, SearchHit};
use crate::app::state::AppState;
use crate::shared::error::AppResult;
use tauri::State;

#[tauri::command]
pub fn search_pages(
    state: State<AppState>,
    workspace_id: String,
    query: String,
    tag_names: Vec<String>,
) -> AppResult<Vec<SearchHit>> {
    super::search(&state.db.lock().unwrap(), &workspace_id, &query, &tag_names)
}

/// The tags of the workspace's database rows, for the search's tag list.
#[tauri::command]
pub fn search_tags(state: State<AppState>, workspace_id: String) -> AppResult<Vec<RowTag>> {
    super::tags(&state.db.lock().unwrap(), &workspace_id)
}
