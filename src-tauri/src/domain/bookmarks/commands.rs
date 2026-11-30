//! Thin Tauri adapter over the bookmarks API.

use super::LinkPreview;
use crate::shared::error::AppResult;

/// Async: the fetch can take seconds and must not hold up the other commands.
#[tauri::command]
pub async fn fetch_link_preview(url: String) -> AppResult<LinkPreview> {
    super::fetch_preview(&url).await
}
