//! SQL for the `workspaces` index table only. The `workspace.json` files are the truth.

use crate::domain::workspaces::model::Workspace;
use crate::shared::error::AppResult;
use rusqlite::{Connection, OptionalExtension, Row, params};

const COLUMNS: &str = "id, name, icon, position, created_at";

fn from_row(r: &Row) -> rusqlite::Result<Workspace> {
    Ok(Workspace {
        id: r.get(0)?,
        name: r.get(1)?,
        icon: r.get(2)?,
        position: r.get(3)?,
        created_at: r.get(4)?,
        extra: serde_json::Map::new(),
    })
}

pub fn upsert(conn: &Connection, ws: &Workspace) -> AppResult<()> {
    conn.execute(
        "INSERT INTO workspaces (id, name, icon, position, created_at) VALUES (?1, ?2, ?3, ?4, ?5)
         ON CONFLICT(id) DO UPDATE SET
           name = excluded.name, icon = excluded.icon, position = excluded.position,
           created_at = excluded.created_at",
        params![ws.id, ws.name, ws.icon, ws.position, ws.created_at],
    )?;
    Ok(())
}

pub fn list(conn: &Connection) -> AppResult<Vec<Workspace>> {
    let mut stmt = conn.prepare(&format!(
        "SELECT {COLUMNS} FROM workspaces ORDER BY position, id"
    ))?;
    let rows = stmt.query_map([], from_row)?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

pub fn get(conn: &Connection, id: &str) -> AppResult<Option<Workspace>> {
    let sql = format!("SELECT {COLUMNS} FROM workspaces WHERE id = ?1");
    Ok(conn.query_row(&sql, [id], from_row).optional()?)
}

/// Removes the workspace row and every index row of its pages.
pub fn delete(conn: &Connection, id: &str) -> AppResult<()> {
    conn.execute(
        "DELETE FROM page_tags WHERE page_id IN (SELECT id FROM pages WHERE workspace_id = ?1)",
        [id],
    )?;
    conn.execute("DELETE FROM tags WHERE workspace_id = ?1", [id])?;
    conn.execute("DELETE FROM page_text WHERE workspace_id = ?1", [id])?;
    conn.execute("DELETE FROM pages WHERE workspace_id = ?1", [id])?;
    conn.execute("DELETE FROM workspaces WHERE id = ?1", [id])?;
    Ok(())
}
