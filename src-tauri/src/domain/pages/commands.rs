//! Thin Tauri adapters over the pages domain API.

use super::{Page, PageMeta};
use crate::app::state::AppState;
use crate::shared::error::{AppError, AppResult};
use tauri::ipc::{InvokeBody, Request};
use tauri::{AppHandle, State};
use tauri_plugin_opener::OpenerExt;

#[tauri::command]
pub fn list_pages(state: State<AppState>, workspace_id: String) -> AppResult<Vec<PageMeta>> {
    super::list(&state.db.lock().unwrap(), &workspace_id)
}

/// Off the main thread, and without the database while the file is read: in iCloud a page
/// may have to be downloaded first, and the window must not freeze for that.
#[tauri::command(async)]
pub fn get_page(state: State<AppState>, id: String) -> AppResult<Page> {
    let folder = super::folder_of(&state.db.lock().unwrap(), &state.notes(), &id)?;
    super::read_in(&folder, &id)
}

#[tauri::command]
pub fn create_page(
    state: State<AppState>,
    workspace_id: String,
    parent_id: Option<String>,
) -> AppResult<Page> {
    super::create(
        &state.db.lock().unwrap(),
        &state.notes(),
        &workspace_id,
        parent_id.as_deref(),
    )
}

#[tauri::command]
pub fn rename_page(state: State<AppState>, id: String, title: String) -> AppResult<PageMeta> {
    super::rename(&state.db.lock().unwrap(), &state.notes(), &id, &title)
}

#[tauri::command]
pub fn set_page_icon(
    state: State<AppState>,
    id: String,
    icon: Option<String>,
) -> AppResult<PageMeta> {
    super::set_icon(
        &state.db.lock().unwrap(),
        &state.notes(),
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
    super::save_content(&state.db.lock().unwrap(), &state.notes(), &id, content)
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
        &state.notes(),
        &id,
        parent_id.as_deref(),
        before_id.as_deref(),
    )
}

#[tauri::command]
pub fn trash_page(state: State<AppState>, id: String) -> AppResult<Vec<String>> {
    super::trash(&state.db.lock().unwrap(), &state.notes(), &id)
}

#[tauri::command]
pub fn restore_page(state: State<AppState>, id: String) -> AppResult<Vec<String>> {
    super::restore(&state.db.lock().unwrap(), &state.notes(), &id)
}

#[tauri::command]
pub fn list_trash(state: State<AppState>, workspace_id: String) -> AppResult<Vec<PageMeta>> {
    super::list_trash(&state.db.lock().unwrap(), &workspace_id)
}

#[tauri::command]
pub fn empty_trash(state: State<AppState>, workspace_id: String) -> AppResult<Vec<String>> {
    super::empty_trash(&state.db.lock().unwrap(), &state.notes(), &workspace_id)
}

#[tauri::command]
pub fn purge_page(state: State<AppState>, id: String) -> AppResult<Vec<String>> {
    super::purge(&state.db.lock().unwrap(), &state.notes(), &id)
}

#[tauri::command]
pub fn set_page_cover(
    state: State<AppState>,
    id: String,
    cover: Option<String>,
) -> AppResult<PageMeta> {
    super::set_cover(
        &state.db.lock().unwrap(),
        &state.notes(),
        &id,
        cover.as_deref(),
    )
}

#[tauri::command]
pub fn create_database(
    state: State<AppState>,
    workspace_id: String,
    parent_id: Option<String>,
    database: serde_json::Value,
) -> AppResult<Page> {
    super::create_database(
        &state.db.lock().unwrap(),
        &state.notes(),
        &workspace_id,
        parent_id.as_deref(),
        database,
    )
}

#[tauri::command]
pub fn set_database(
    state: State<AppState>,
    id: String,
    database: serde_json::Value,
) -> AppResult<Page> {
    super::set_database(&state.db.lock().unwrap(), &state.notes(), &id, database)
}

#[tauri::command]
pub fn patch_page_properties(
    state: State<AppState>,
    id: String,
    patch: serde_json::Map<String, serde_json::Value>,
) -> AppResult<PageMeta> {
    super::patch_properties(&state.db.lock().unwrap(), &state.notes(), &id, patch)
}

/// The file is the raw request body (no JSON round trip for megabytes of image); the page id
/// and the original file name travel in headers.
#[tauri::command]
pub fn save_attachment(state: State<AppState>, request: Request<'_>) -> AppResult<String> {
    let InvokeBody::Raw(bytes) = request.body() else {
        return Err(AppError::InvalidInput(
            "the file must be sent as raw bytes".into(),
        ));
    };
    let header = |name: &str| {
        request
            .headers()
            .get(name)
            .and_then(|v| v.to_str().ok())
            .unwrap_or_default()
    };
    super::save_attachment(
        &state.db.lock().unwrap(),
        &state.notes(),
        header("x-page-id"),
        header("x-file-name"),
        bytes,
    )
}

/// Absolute path of an attachment, for the webview's asset protocol.
#[tauri::command]
pub fn attachment_path(state: State<AppState>, page_id: String, file: String) -> AppResult<String> {
    let path = super::attachment_path(&state.db.lock().unwrap(), &state.notes(), &page_id, &file)?;
    Ok(path.to_string_lossy().into_owned())
}

/// Opens an attachment in the Mac's default app for it. Only files inside the page's own
/// attachment folder can be named, so the webview cannot open arbitrary paths.
#[tauri::command]
pub fn open_attachment(
    app: AppHandle,
    state: State<AppState>,
    page_id: String,
    file: String,
) -> AppResult<()> {
    let path = super::attachment_path(&state.db.lock().unwrap(), &state.notes(), &page_id, &file)?;
    if !path.is_file() {
        return Err(AppError::NotFound(format!("attachment {file}")));
    }
    app.opener()
        .open_path(path.to_string_lossy(), None::<&str>)
        .map_err(|e| AppError::Io(std::io::Error::other(e.to_string())))
}
