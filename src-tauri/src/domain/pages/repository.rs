//! SQL for the `pages` index table only. The page files, not this table, are the truth.

use crate::domain::pages::model::{PageKind, PageMeta};
use crate::shared::error::AppResult;
use rusqlite::{Connection, OptionalExtension, Row, params};
use std::collections::HashSet;

const COLUMNS: &str = "id, workspace_id, parent_id, title, icon, cover, kind, position, created_at, updated_at, trashed_at, properties";

fn from_row(r: &Row) -> rusqlite::Result<PageMeta> {
    let kind: String = r.get(6)?;
    Ok(PageMeta {
        id: r.get(0)?,
        workspace_id: r.get(1)?,
        parent_id: r.get(2)?,
        title: r.get(3)?,
        icon: r.get(4)?,
        cover: r.get(5)?,
        kind: PageKind::from(kind),
        position: r.get(7)?,
        created_at: r.get(8)?,
        updated_at: r.get(9)?,
        trashed_at: r.get(10)?,
        tags: Vec::new(),
        // Written by this app as an object; anything else reads as no values.
        properties: r
            .get::<_, Option<String>>(11)?
            .and_then(|json| serde_json::from_str(&json).ok())
            .unwrap_or_default(),
    })
}

/// The tag ids of one page, in the order they were added.
fn tags_of(conn: &Connection, page_id: &str) -> AppResult<Vec<String>> {
    let mut stmt =
        conn.prepare("SELECT tag_id FROM page_tags WHERE page_id = ?1 ORDER BY position")?;
    let rows = stmt.query_map([page_id], |r| r.get(0))?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

fn query(conn: &Connection, sql: &str, params: impl rusqlite::Params) -> AppResult<Vec<PageMeta>> {
    let mut stmt = conn.prepare(sql)?;
    let mut pages = stmt
        .query_map(params, from_row)?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    for page in &mut pages {
        page.tags = tags_of(conn, &page.id)?;
    }
    Ok(pages)
}

pub fn upsert(conn: &Connection, p: &PageMeta) -> AppResult<()> {
    let properties = (!p.properties.is_empty())
        .then(|| serde_json::Value::Object(p.properties.clone()).to_string());
    conn.execute(
        "INSERT INTO pages (id, workspace_id, parent_id, title, icon, cover, kind, position, created_at, updated_at, trashed_at, properties)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)
         ON CONFLICT(id) DO UPDATE SET
           workspace_id = excluded.workspace_id, parent_id = excluded.parent_id, title = excluded.title,
           icon = excluded.icon, cover = excluded.cover, kind = excluded.kind, position = excluded.position,
           created_at = excluded.created_at, updated_at = excluded.updated_at, trashed_at = excluded.trashed_at,
           properties = excluded.properties",
        params![
            p.id, p.workspace_id, p.parent_id, p.title, p.icon, p.cover, p.kind.as_str(), p.position,
            p.created_at, p.updated_at, p.trashed_at, properties
        ],
    )?;
    conn.execute("DELETE FROM page_tags WHERE page_id = ?1", [&p.id])?;
    for (position, tag_id) in p.tags.iter().enumerate() {
        conn.execute(
            "INSERT OR IGNORE INTO page_tags (page_id, tag_id, position) VALUES (?1, ?2, ?3)",
            params![p.id, tag_id, position as i64],
        )?;
    }
    Ok(())
}

/// Deletes every row of `ws_id` whose id is not in `keep`.
pub fn delete_missing(conn: &Connection, ws_id: &str, keep: &HashSet<&str>) -> AppResult<()> {
    let mut stmt = conn.prepare("SELECT id FROM pages WHERE workspace_id = ?1")?;
    let ids = stmt
        .query_map([ws_id], |r| r.get::<_, String>(0))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    for id in ids.iter().filter(|id| !keep.contains(id.as_str())) {
        delete(conn, id)?;
    }
    Ok(())
}

/// Pages of `ws_id` that are not in the trash, ordered by parent, then position.
pub fn list(conn: &Connection, ws_id: &str) -> AppResult<Vec<PageMeta>> {
    let sql = format!(
        "SELECT {COLUMNS} FROM pages WHERE workspace_id = ?1 AND trashed_at IS NULL
         ORDER BY parent_id, position, id"
    );
    query(conn, &sql, [ws_id])
}

pub fn get_meta(conn: &Connection, id: &str) -> AppResult<Option<PageMeta>> {
    let sql = format!("SELECT {COLUMNS} FROM pages WHERE id = ?1");
    Ok(query(conn, &sql, [id])?.pop())
}

/// Every child of `parent_id` in `ws_id`, trashed ones included, ordered by position. `None` is
/// the top level as the tree shows it: pages without a parent, and orphans whose parent is not
/// indexed.
pub fn siblings(
    conn: &Connection,
    ws_id: &str,
    parent_id: Option<&str>,
) -> AppResult<Vec<PageMeta>> {
    let sql = format!(
        "SELECT {COLUMNS} FROM pages
         WHERE workspace_id = ?1
           AND (parent_id IS ?2 OR (?2 IS NULL AND parent_id NOT IN (SELECT id FROM pages)))
         ORDER BY position, id"
    );
    query(conn, &sql, params![ws_id, parent_id])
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

/// `id` and every page below it (any depth), trashed or not. Cycles end the walk.
pub fn subtree(conn: &Connection, id: &str) -> AppResult<Vec<PageMeta>> {
    let sql = format!(
        "WITH RECURSIVE tree(id) AS (
           SELECT ?1
           UNION
           SELECT p.id FROM pages p JOIN tree t ON p.parent_id = t.id
         )
         SELECT {COLUMNS} FROM pages WHERE id IN (SELECT id FROM tree)"
    );
    query(conn, &sql, [id])
}

/// Trashed pages of `ws_id` that are the top of what one "move to trash" removed: a page whose
/// parent is not in the trash, or went there at another time. Newest first.
pub fn list_trash(conn: &Connection, ws_id: &str) -> AppResult<Vec<PageMeta>> {
    let cols = COLUMNS
        .split(", ")
        .map(|c| format!("p.{c}"))
        .collect::<Vec<_>>()
        .join(", ");
    let sql = format!(
        "SELECT {cols} FROM pages p LEFT JOIN pages parent ON parent.id = p.parent_id
         WHERE p.workspace_id = ?1 AND p.trashed_at IS NOT NULL
           AND (parent.id IS NULL OR parent.trashed_at IS NOT p.trashed_at)
         ORDER BY p.trashed_at DESC, p.id"
    );
    query(conn, &sql, [ws_id])
}

pub fn delete(conn: &Connection, id: &str) -> AppResult<()> {
    conn.execute("DELETE FROM page_tags WHERE page_id = ?1", [id])?;
    conn.execute("DELETE FROM pages WHERE id = ?1", [id])?;
    Ok(())
}

/// Removes the index rows of every page of a workspace, with their tag links.
pub fn delete_workspace(conn: &Connection, ws_id: &str) -> AppResult<()> {
    conn.execute(
        "DELETE FROM page_tags WHERE page_id IN (SELECT id FROM pages WHERE workspace_id = ?1)",
        [ws_id],
    )?;
    conn.execute("DELETE FROM pages WHERE workspace_id = ?1", [ws_id])?;
    Ok(())
}
