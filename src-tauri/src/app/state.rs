use rusqlite::Connection;
use std::path::PathBuf;
use std::sync::{Mutex, RwLock};

pub struct AppState {
    pub db: Mutex<Connection>,
    /// Root of the page files (`format.json`, `workspaces/`). Never holds SQLite files.
    /// It changes once at most while the app runs: when the notes move to iCloud.
    notes_dir: RwLock<PathBuf>,
}

impl AppState {
    pub fn new(conn: Connection, notes_dir: PathBuf) -> Self {
        Self {
            db: Mutex::new(conn),
            notes_dir: RwLock::new(notes_dir),
        }
    }

    pub fn notes(&self) -> PathBuf {
        self.notes_dir.read().unwrap().clone()
    }

    pub fn set_notes(&self, dir: PathBuf) {
        *self.notes_dir.write().unwrap() = dir;
    }
}
