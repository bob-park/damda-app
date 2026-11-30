//! SQL for the `pages` index table only. The page files, not this table, are the truth.

use crate::domain::pages::model::{PageKind, PageMeta};
use crate::shared::error::AppResult;
use rusqlite::{Connection, OptionalExtension, Row, params};
use std::collections::HashSet;

const COLUMNS: &str =
    "id, parent_id, title, icon, kind, position, created_at, updated_at, trashed_at";

fn from_row(r: &Row) -> rusqlite::Result<PageMeta> {
    let kind: String = r.get(4)?;
    Ok(PageMeta {
        id: r.get(0)?,
        parent_id: r.get(1)?,
        title: r.get(2)?,
        icon: r.get(3)?,
        kind: PageKind::from(kind),
        position: r.get(5)?,
        created_at: r.get(6)?,
        updated_at: r.get(7)?,
        trashed_at: r.get(8)?,
    })
}

fn query(conn: &Connection, sql: &str, params: impl rusqlite::Params) -> AppResult<Vec<PageMeta>> {
    let mut stmt = conn.prepare(sql)?;
    let rows = stmt.query_map(params, from_row)?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

pub fn upsert(conn: &Connection, p: &PageMeta) -> AppResult<()> {
    conn.execute(
        "INSERT INTO pages (id, parent_id, title, icon, kind, position, created_at, updated_at, trashed_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)
         ON CONFLICT(id) DO UPDATE SET
           parent_id = excluded.parent_id, title = excluded.title, icon = excluded.icon,
           kind = excluded.kind, position = excluded.position, created_at = excluded.created_at,
           updated_at = excluded.updated_at, trashed_at = excluded.trashed_at",
        params![
            p.id, p.parent_id, p.title, p.icon, p.kind.as_str(), p.position, p.created_at,
            p.updated_at, p.trashed_at
        ],
    )?;
    Ok(())
}

/// Deletes every row whose id is not in `keep`.
pub fn delete_missing(conn: &Connection, keep: &HashSet<&str>) -> AppResult<()> {
    let mut stmt = conn.prepare("SELECT id FROM pages")?;
    let ids = stmt
        .query_map([], |r| r.get::<_, String>(0))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    for id in ids.iter().filter(|id| !keep.contains(id.as_str())) {
        conn.execute("DELETE FROM pages WHERE id = ?1", [id])?;
    }
    Ok(())
}

/// Pages that are not in the trash, ordered by parent, then position.
pub fn list(conn: &Connection) -> AppResult<Vec<PageMeta>> {
    let sql = format!(
        "SELECT {COLUMNS} FROM pages WHERE trashed_at IS NULL ORDER BY parent_id, position, id"
    );
    query(conn, &sql, [])
}

pub fn get_meta(conn: &Connection, id: &str) -> AppResult<Option<PageMeta>> {
    let sql = format!("SELECT {COLUMNS} FROM pages WHERE id = ?1");
    Ok(conn.query_row(&sql, [id], from_row).optional()?)
}

/// Every child of `parent_id`, trashed ones included, ordered by position. `None` is the top
/// level as the tree shows it: pages without a parent, and orphans whose parent is not indexed.
pub fn siblings(conn: &Connection, parent_id: Option<&str>) -> AppResult<Vec<PageMeta>> {
    let sql = format!(
        "SELECT {COLUMNS} FROM pages
         WHERE parent_id IS ?1
            OR (?1 IS NULL AND parent_id NOT IN (SELECT id FROM pages))
         ORDER BY position, id"
    );
    query(conn, &sql, [parent_id])
}

/// Ids of `id`'s ancestors, nearest first. Stops at a missing parent or a cycle.
pub fn ancestors(conn: &Connection, id: &str) -> AppResult<Vec<String>> {
    let mut out: Vec<String> = Vec::new();
    let mut current = id.to_string();
    loop {
        let parent: Option<Option<String>> = conn
            .query_row(
                "SELECT parent_id FROM pages WHERE id = ?1",
                [&current],
                |r| r.get(0),
            )
            .optional()?;
        match parent.flatten() {
            Some(p) if p != id && !out.contains(&p) => {
                out.push(p.clone());
                current = p;
            }
            _ => return Ok(out),
        }
    }
}
