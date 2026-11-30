//! Looks at the notes folder every few seconds while it is in iCloud, to pick up what
//! another Mac changed. A timer, not a file watcher (decided with the user: no new dependency).

use crate::app::i18n;
use crate::app::state::AppState;
use crate::domain::storage::commands::{PAGES_CHANGED, STORAGE_CHANGED, now_ms};
use crate::domain::storage::tracker;
use crate::domain::{settings, tags, workspaces};
use std::time::{Duration, SystemTime};
use tauri::{AppHandle, Emitter, Manager};

const EVERY: Duration = Duration::from_secs(5);

pub fn spawn(app: AppHandle) {
    std::thread::spawn(move || {
        let mut problems = 0;
        loop {
            std::thread::sleep(EVERY);
            let state = app.state::<AppState>();
            // Held for the whole round, so a scan never sees a command half-way through its writes.
            let conn = state.db.lock().unwrap();
            let Some(outside) = tracker::with(|t| t.scan(SystemTime::now(), now_ms())) else {
                continue;
            };
            if !outside.is_empty() {
                // A file from a Mac on an older build may still carry page tags.
                // (`conn` is held here: the labels come from it, not from `i18n::current`.)
                let locale = settings::locale(&conn).unwrap_or(settings::LocalePref::System);
                let column = i18n::labels(i18n::resolve(locale)).tags_column;
                tags::into_properties_everywhere(&state.notes(), column);
                if let Err(e) = workspaces::reindex_all(&conn, &state.notes()) {
                    log::warn!("reindex after an outside change failed: {e}");
                }
                let _ = app.emit(PAGES_CHANGED, &outside.pages);
            }
            drop(conn);
            let now = tracker::with(|t| t.problems()).unwrap_or(0);
            if now != problems {
                problems = now;
                let _ = app.emit(STORAGE_CHANGED, ());
            }
        }
    });
}
