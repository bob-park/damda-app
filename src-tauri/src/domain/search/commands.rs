//! Thin Tauri adapter over the search API.

use super::SearchHit;
use crate::app::state::AppState;
use crate::shared::error::AppResult;
use tauri::State;

#[tauri::command]
pub fn search_pages(
    state: State<AppState>,
    workspace_id: String,
    query: String,
    tag_ids: Vec<String>,
) -> AppResult<Vec<SearchHit>> {
    super::search(&state.db.lock().unwrap(), &workspace_id, &query, &tag_ids)
}
