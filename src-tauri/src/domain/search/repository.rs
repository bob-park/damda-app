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
    Ok(())
}

pub fn remove_workspace(conn: &Connection, ws_id: &str) -> AppResult<()> {
    conn.execute("DELETE FROM page_text WHERE workspace_id = ?1", [ws_id])?;
    Ok(())
}

/// `AND page_id IN (pages carrying every one of the tags)`, with its parameters appended.
fn tag_clause(tag_ids: &[String], args: &mut Vec<String>) -> String {
    if tag_ids.is_empty() {
        return String::new();
    }
    let marks = tag_ids
        .iter()
        .map(|id| {
            args.push(id.clone());
            format!("?{}", args.len())
        })
        .collect::<Vec<_>>()
        .join(", ");
    format!(
        " AND page_id IN (SELECT page_id FROM page_tags WHERE tag_id IN ({marks})
                          GROUP BY page_id HAVING count(DISTINCT tag_id) = {})",
        tag_ids.len()
    )
}

/// Rows of `ws_id` whose title or body, or the name of one of whose tags, contains `text`
/// (`None` = every row), carrying all `tag_ids`.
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
            // A page also matches by the name of one of its tags (case-insensitive for ASCII).
            let by_tag = " OR page_id IN (SELECT pt.page_id FROM page_tags pt JOIN tags t ON t.id = pt.tag_id
                                  WHERE t.workspace_id = ?1 AND t.name LIKE ?2 ESCAPE '\\')";
            if text.chars().count() < 3 {
                // The trigram index needs three characters; shorter text is a plain scan.
                format!(" AND (title LIKE ?2 ESCAPE '\\' OR body LIKE ?2 ESCAPE '\\'{by_tag})")
            } else {
                // One quoted phrase: FTS operators, `*` and quotes inside it are just characters.
                args.push(format!("\"{}\"", text.replace('"', "\"\"")));
                // FTS5 refuses MATCH inside an OR; a subquery keeps it on its own.
                format!(
                    " AND (page_id IN (SELECT page_id FROM page_text WHERE page_text MATCH ?3){by_tag})"
                )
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
