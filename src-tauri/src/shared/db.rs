//! Opens the SQLite database and applies migrations tracked by `PRAGMA user_version`.

use crate::shared::error::{AppError, AppResult};
use rusqlite::Connection;
use std::path::Path;

/// One entry per schema version, applied in order. Never edit a shipped entry; append a new file.
const MIGRATIONS: &[&str] = &[
    include_str!("migrations/0001_init.sql"),
    include_str!("migrations/0002_pages.sql"),
    include_str!("migrations/0003_workspaces.sql"),
    include_str!("migrations/0004_tags.sql"),
    include_str!("migrations/0005_search.sql"),
    include_str!("migrations/0006_databases.sql"),
    include_str!("migrations/0007_row_tags.sql"),
];

pub fn open(path: &Path) -> AppResult<Connection> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let mut conn = Connection::open(path)?;
    migrate(&mut conn)?;
    Ok(conn)
}

#[cfg(test)]
pub fn open_in_memory() -> AppResult<Connection> {
    let mut conn = Connection::open_in_memory()?;
    migrate(&mut conn)?;
    Ok(conn)
}

fn migrate(conn: &mut Connection) -> AppResult<()> {
    let current: i64 = conn.query_row("PRAGMA user_version", [], |r| r.get(0))?;
    let supported = MIGRATIONS.len() as i64;
    if current > supported {
        // Running against a schema we don't know could corrupt user data: stop instead.
        return Err(AppError::SchemaTooNew {
            found: current,
            supported,
        });
    }
    for (i, sql) in MIGRATIONS.iter().enumerate().skip(current as usize) {
        let tx = conn.transaction()?;
        tx.execute_batch(sql)?;
        tx.pragma_update(None, "user_version", (i + 1) as i64)?;
        tx.commit()?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::settings::repository;

    #[test]
    fn refuses_a_database_from_a_newer_app() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("app.db");
        open(&path)
            .unwrap()
            .pragma_update(None, "user_version", 99)
            .unwrap();
        let err = open(&path).unwrap_err();
        assert!(
            matches!(err, AppError::SchemaTooNew { found: 99, .. }),
            "{err:?}"
        );
        assert_eq!(err.code(), "SCHEMA_TOO_NEW");
    }

    #[test]
    fn open_creates_missing_parent_dirs() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("a/b/app.db");
        open(&path).unwrap();
        assert!(path.exists());
    }

    #[test]
    fn reopen_keeps_user_values() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("app.db");
        repository::set(&open(&path).unwrap(), "greeting", "Hi").unwrap();

        let conn = open(&path).unwrap();
        assert_eq!(
            repository::get(&conn, "greeting").unwrap().as_deref(),
            Some("Hi")
        );
        let version: i64 = conn
            .query_row("PRAGMA user_version", [], |r| r.get(0))
            .unwrap();
        assert_eq!(version, MIGRATIONS.len() as i64);
    }

    #[test]
    fn migration_2_adds_pages_to_an_existing_v1_database() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("app.db");
        {
            let conn = Connection::open(&path).unwrap();
            conn.execute_batch(MIGRATIONS[0]).unwrap();
            conn.pragma_update(None, "user_version", 1).unwrap();
            repository::set(&conn, "greeting", "Hi").unwrap();
        }

        let conn = open(&path).unwrap();
        let pages: i64 = conn
            .query_row("SELECT count(*) FROM pages", [], |r| r.get(0))
            .unwrap();
        assert_eq!(pages, 0);
        assert_eq!(
            repository::get(&conn, "greeting").unwrap().as_deref(),
            Some("Hi")
        );
    }

    #[test]
    fn migration_3_recreates_pages_with_a_workspace_column() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("app.db");
        {
            let conn = Connection::open(&path).unwrap();
            conn.execute_batch(MIGRATIONS[0]).unwrap();
            conn.execute_batch(MIGRATIONS[1]).unwrap();
            conn.pragma_update(None, "user_version", 2).unwrap();
            conn.execute(
                "INSERT INTO pages VALUES ('p', NULL, 't', NULL, 'page', 1.0, 1, 1, NULL)",
                [],
            )
            .unwrap();
            repository::set(&conn, "greeting", "Hi").unwrap();
        }

        let conn = open(&path).unwrap();
        // The index is rebuilt from the files at startup, so the old rows are simply dropped.
        let pages: i64 = conn
            .query_row("SELECT count(workspace_id) FROM pages", [], |r| r.get(0))
            .unwrap();
        assert_eq!(pages, 0);
        let workspaces: i64 = conn
            .query_row("SELECT count(*) FROM workspaces", [], |r| r.get(0))
            .unwrap();
        assert_eq!(workspaces, 0);
        assert_eq!(
            repository::get(&conn, "greeting").unwrap().as_deref(),
            Some("Hi")
        );
    }

    #[test]
    fn migration_6_adds_the_properties_column() {
        let conn = open_in_memory().unwrap();
        conn.execute(
            "INSERT INTO pages (id, workspace_id, title, kind, position, created_at, updated_at, properties)
             VALUES ('p', 'w', 't', 'page', 1.0, 1, 1, '{\"a\":1}')",
            [],
        )
        .unwrap();
        let stored: String = conn
            .query_row("SELECT properties FROM pages WHERE id = 'p'", [], |r| {
                r.get(0)
            })
            .unwrap();
        assert_eq!(stored, "{\"a\":1}");
    }
}
