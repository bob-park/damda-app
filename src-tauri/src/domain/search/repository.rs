//! SQL for the `page_text` full-text table. Rebuildable from the page files like every index.

use crate::shared::error::AppResult;
use rusqlite::{Connection, params, params_from_iter};

/// One indexed page that matched.
pub struct Row {
    pub page_id: String,
    pub title: String,
    pub body: String,
}

/// Replaces the row of one page. Trashed pages are simply not indexed (pass `None`).
pub fn put(
    conn: &Connection,
    ws_id: &str,
    page_id: &str,
    text: Option<(&str, &str)>,
) -> AppResult<()> {
    conn.execute("DELETE FROM page_text WHERE page_id = ?1", [page_id])?;
    if let Some((title, body)) = text {
        conn.execute(
            "INSERT INTO page_text (page_id, workspace_id, title, body) VALUES (?1, ?2, ?3, ?4)",
            params![page_id, ws_id, title, body],
        )?;
    }
    Ok(())
}

/// Drops the rows of pages that are no longer indexed at all.
pub fn prune(conn: &Connection, ws_id: &str) -> AppResult<()> {
    conn.execute(
        "DELETE FROM page_text WHERE workspace_id = ?1 AND page_id NOT IN (SELECT id FROM pages)",
        [ws_id],
    )?;
    conn.execute(
        "DELETE FROM row_tags WHERE workspace_id = ?1 AND page_id NOT IN (SELECT id FROM pages)",
        [ws_id],
    )?;
    Ok(())
}

/// Replaces the tag names of one row.
pub fn put_tags(
    conn: &Connection,
    ws_id: &str,
    page_id: &str,
    tags: &[(&str, &str)],
) -> AppResult<()> {
    conn.execute("DELETE FROM row_tags WHERE page_id = ?1", [page_id])?;
    for (name, color) in tags {
        conn.execute(
            "INSERT OR IGNORE INTO row_tags (page_id, workspace_id, name, color) VALUES (?1, ?2, ?3, ?4)",
            params![page_id, ws_id, name, color],
        )?;
    }
    Ok(())
}

/// Each tag name in use once, with the color it was first given, by name.
pub fn row_tags(conn: &Connection, ws_id: &str) -> AppResult<Vec<super::RowTag>> {
    let mut stmt = conn.prepare(
        "SELECT name, (SELECT color FROM row_tags f WHERE f.workspace_id = ?1 AND f.name = r.name ORDER BY f.rowid LIMIT 1)
         FROM row_tags r WHERE workspace_id = ?1 GROUP BY name ORDER BY name COLLATE NOCASE",
    )?;
    let rows = stmt.query_map([ws_id], |r| {
        Ok(super::RowTag {
            name: r.get(0)?,
            color: r.get(1)?,
        })
    })?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

pub fn remove_workspace(conn: &Connection, ws_id: &str) -> AppResult<()> {
    conn.execute("DELETE FROM page_text WHERE workspace_id = ?1", [ws_id])?;
    conn.execute("DELETE FROM row_tags WHERE workspace_id = ?1", [ws_id])?;
    Ok(())
}

/// `AND page_id IN (rows carrying every one of the tag names)`, with its parameters appended.
fn tag_clause(tag_names: &[String], args: &mut Vec<String>) -> String {
    if tag_names.is_empty() {
        return String::new();
    }
    let marks = tag_names
        .iter()
        .map(|id| {
            args.push(id.clone());
            format!("?{}", args.len())
        })
        .collect::<Vec<_>>()
        .join(", ");
    format!(
        " AND page_id IN (SELECT page_id FROM row_tags WHERE workspace_id = ?1 AND name IN ({marks})
                          GROUP BY page_id HAVING count(DISTINCT name) = {})",
        tag_names.len()
    )
}

/// Rows of `ws_id` whose title or body contains `text` (`None` = every row), carrying all `tag_ids`.
pub fn find(
    conn: &Connection,
    ws_id: &str,
    text: Option<&str>,
    tag_ids: &[String],
    limit: usize,
) -> AppResult<Vec<Row>> {
    let mut args = vec![ws_id.to_string()];
    let condition = match text {
        None => String::new(),
        Some(text) => {
            let escaped = text
                .replace('\\', "\\\\")
                .replace('%', "\\%")
                .replace('_', "\\_");
            args.push(format!("%{escaped}%"));
            if text.chars().count() < 3 {
                // The trigram index needs three characters; shorter text is a plain scan.
                " AND (title LIKE ?2 ESCAPE '\\' OR body LIKE ?2 ESCAPE '\\')".to_string()
            } else {
                // One quoted phrase: FTS operators, `*` and quotes inside it are just characters.
                args.push(format!("\"{}\"", text.replace('"', "\"\"")));
                " AND page_text MATCH ?3".to_string()
            }
        }
    };
    let tags = tag_clause(tag_ids, &mut args);
    let sql = format!(
        "SELECT page_id, title, body FROM page_text WHERE workspace_id = ?1{condition}{tags} LIMIT {limit}"
    );
    let mut stmt = conn.prepare(&sql)?;
    let rows = stmt.query_map(params_from_iter(args.iter()), |r| {
        Ok(Row {
            page_id: r.get(0)?,
            title: r.get(1)?,
            body: r.get(2)?,
        })
    })?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}
