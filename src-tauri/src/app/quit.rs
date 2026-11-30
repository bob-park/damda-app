//! Gives the windows a moment to save pending edits before the process exits.

use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;
use tauri::{AppHandle, Emitter, ExitRequestApi};

/// Windows flush their autosave when they receive this.
pub const BEFORE_QUIT: &str = "app://before-quit";

/// Long enough for a save command to run, short enough not to feel like a hang.
const GRACE: Duration = Duration::from_millis(400);

static FLUSHING: AtomicBool = AtomicBool::new(false);

/// First exit request (Cmd+Q, tray Quit, restart): hold it, tell the windows, exit after `GRACE`.
/// The exit that follows passes straight through.
pub fn on_exit_requested(app: &AppHandle, api: &ExitRequestApi) {
    if FLUSHING.swap(true, Ordering::SeqCst) {
        return;
    }
    api.prevent_exit();
    let _ = app.emit(BEFORE_QUIT, ());
    let app = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(GRACE);
        app.exit(0);
    });
}
