//! SQL for the `tags` index table. `page_tags` is written by the pages repository.

use crate::domain::tags::model::Tag;
use crate::shared::error::AppResult;
use rusqlite::{Connection, OptionalExtension, Row, params};

fn from_row(r: &Row) -> rusqlite::Result<(String, Tag)> {
    Ok((
        r.get(1)?,
        Tag {
            id: r.get(0)?,
            name: r.get(2)?,
            color: r.get(3)?,
            position: r.get(4)?,
            extra: serde_json::Map::new(),
        },
    ))
}

const COLUMNS: &str = "id, workspace_id, name, color, position";

pub fn list(conn: &Connection, ws_id: &str) -> AppResult<Vec<Tag>> {
    let sql = format!("SELECT {COLUMNS} FROM tags WHERE workspace_id = ?1 ORDER BY position, id");
    let mut stmt = conn.prepare(&sql)?;
    let rows = stmt.query_map([ws_id], |r| from_row(r).map(|(_, tag)| tag))?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

/// The workspace a tag belongs to.
pub fn workspace_of(conn: &Connection, id: &str) -> AppResult<Option<String>> {
    Ok(conn
        .query_row("SELECT workspace_id FROM tags WHERE id = ?1", [id], |r| {
            r.get(0)
        })
        .optional()?)
}

/// Makes the rows of `ws_id` equal to `tags`.
pub fn replace_all(conn: &Connection, ws_id: &str, tags: &[Tag]) -> AppResult<()> {
    conn.execute("DELETE FROM tags WHERE workspace_id = ?1", [ws_id])?;
    for tag in tags {
        conn.execute(
            "INSERT OR REPLACE INTO tags (id, workspace_id, name, color, position) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![tag.id, ws_id, tag.name, tag.color, tag.position],
        )?;
    }
    Ok(())
}

/// Ids of the pages that carry the tag.
pub fn pages_with(conn: &Connection, tag_id: &str) -> AppResult<Vec<String>> {
    let mut stmt = conn.prepare("SELECT page_id FROM page_tags WHERE tag_id = ?1")?;
    let rows = stmt.query_map([tag_id], |r| r.get(0))?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

pub fn delete_workspace(conn: &Connection, ws_id: &str) -> AppResult<()> {
    conn.execute("DELETE FROM tags WHERE workspace_id = ?1", [ws_id])?;
    Ok(())
}
