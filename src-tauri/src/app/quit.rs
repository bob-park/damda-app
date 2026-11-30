//! Lets the windows save pending edits before the process exits.

use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;
use tauri::{AppHandle, Emitter, ExitRequestApi};

/// Windows flush their autosave when they receive this; the main window then calls `confirm_quit`.
pub const BEFORE_QUIT: &str = "app://before-quit";

/// How long to wait for `confirm_quit` before exiting anyway (no window, or a hung webview).
const TIMEOUT: Duration = Duration::from_secs(2);
/// A restart cannot be held, so it waits this long for the saves instead.
const RESTART_GRACE: Duration = Duration::from_millis(400);

static FLUSHING: AtomicBool = AtomicBool::new(false);

/// First exit request (Cmd+Q, tray Quit): hold it and tell the windows. The app exits when the
/// main window confirms, or after `TIMEOUT`. The exit that follows passes straight through.
pub fn on_exit_requested(app: &AppHandle, api: &ExitRequestApi) {
    if FLUSHING.swap(true, Ordering::SeqCst) {
        return;
    }
    api.prevent_exit();
    let _ = app.emit(BEFORE_QUIT, ());
    let app = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(TIMEOUT);
        app.exit(0);
    });
}

/// Sent by the main window after it flushed. Commands run in the order they were sent, so by
/// the time this one runs, the saves before it are on disk.
#[tauri::command]
pub fn confirm_quit(app: AppHandle) {
    if FLUSHING.load(Ordering::SeqCst) {
        app.exit(0);
    }
}

/// Before `AppHandle::restart`, which Tauri does not let `ExitRequested` hold back.
pub fn flush_before_restart(app: &AppHandle) {
    let _ = app.emit(BEFORE_QUIT, ());
    std::thread::sleep(RESTART_GRACE);
}
