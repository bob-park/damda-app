//! Thin Tauri adapters over the notion domain API. The token arrives with each call and is
//! never stored.

use super::{Options, Report, Root};
use crate::app::notion_http::Http;
use crate::app::state::AppState;
use crate::domain::storage::commands::STORAGE_CHANGED;
use crate::shared::error::{AppError, AppResult};
use serde::Serialize;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use tauri::{AppHandle, Emitter, Manager, State};

pub const IMPORT_PROGRESS: &str = "import://progress";
pub const IMPORT_DONE: &str = "import://done";

/// One import at a time, and the switch that stops it.
#[derive(Default)]
pub struct ImportState {
    running: AtomicBool,
    cancel: Arc<AtomicBool>,
}

#[derive(Clone, Serialize)]
struct Progress<'a> {
    pages: u32,
    current: &'a str,
}

/// The pages and databases the token can reach whose parent it cannot.
#[tauri::command]
pub async fn notion_roots(token: String) -> AppResult<Vec<Root>> {
    tauri::async_runtime::spawn_blocking(move || super::roots(&Http::new(token)?))
        .await
        .map_err(|e| AppError::Remote(e.to_string()))?
}

/// Starts the import and returns at once. Progress arrives as `import://progress`, the result
/// as `import://done`.
#[tauri::command]
pub fn notion_import(
    app: AppHandle,
    import: State<ImportState>,
    token: String,
    workspace_id: String,
    roots: Vec<Root>,
    overwrite_edited: bool,
) -> AppResult<()> {
    if import.running.swap(true, Ordering::SeqCst) {
        return Err(AppError::InvalidInput(
            "an import is already running".into(),
        ));
    }
    import.cancel.store(false, Ordering::SeqCst);
    let cancel = import.cancel.clone();
    std::thread::spawn(move || {
        // Cleared however the thread ends, even by a panic: otherwise no import could start
        // again until the app restarts.
        struct Running(AppHandle);
        impl Drop for Running {
            fn drop(&mut self) {
                self.0
                    .state::<ImportState>()
                    .running
                    .store(false, Ordering::SeqCst);
            }
        }
        let running = Running(app.clone());
        let state = app.state::<AppState>();
        let options = Options {
            workspace_id,
            roots,
            overwrite_edited,
        };
        let progress = |pages: u32, current: &str| {
            let _ = app.emit(IMPORT_PROGRESS, Progress { pages, current });
        };
        let report = match Http::new(token) {
            Ok(api) => super::run(
                &api,
                &state.db,
                &state.notes(),
                &options,
                &cancel,
                &progress,
            ),
            Err(e) => Report {
                error: Some(e.to_string()),
                ..Report::default()
            },
        };
        drop(running);
        let _ = app.emit(IMPORT_DONE, report);
        // Every window refetches: the page lists changed under them.
        let _ = app.emit(STORAGE_CHANGED, ());
    });
    Ok(())
}

/// Stops the running import after the page it is on.
#[tauri::command]
pub fn notion_cancel(import: State<ImportState>) {
    import.cancel.store(true, Ordering::SeqCst);
}
