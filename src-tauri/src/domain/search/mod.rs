//! Search over page titles and bodies of one workspace, optionally narrowed by tags.

pub mod commands;
pub mod repository;

use crate::domain::pages::{self, Page, PageMeta};
use crate::shared::error::AppResult;
use rusqlite::Connection;
use serde::Serialize;
use serde_json::Value;

const MAX_HITS: usize = 50;
/// Rows looked at before ranking; more than a person scrolls through.
const SCAN_LIMIT: usize = 500;
/// Characters of body shown on each side of the match.
const SNIPPET_RADIUS: usize = 40;

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchHit {
    pub page: PageMeta,
    /// Body text around the first match; empty when only the title matched.
    pub snippet: String,
}

/// Text of BlockNote inline content: a string, or runs and links, at any depth.
fn inline_text(value: &Value, out: &mut String) {
    match value {
        Value::String(text) => out.push_str(text),
        Value::Array(items) => items.iter().for_each(|item| inline_text(item, out)),
        Value::Object(map) => {
            if let Some(Value::String(text)) = map.get("text") {
                out.push_str(text);
            }
            // Links and table cells nest their runs under `content`; tables add `rows` and `cells`.
            for key in ["content", "rows", "cells"] {
                if let Some(inner) = map.get(key) {
                    let before = out.len();
                    inline_text(inner, out);
                    if key != "content" && out.len() > before {
                        out.push(' ');
                    }
                }
            }
        }
        _ => {}
    }
}

fn collect(blocks: &Value, out: &mut String) {
    let Value::Array(blocks) = blocks else {
        return;
    };
    for block in blocks {
        let Some(map) = block.as_object().filter(|m| m.contains_key("type")) else {
            continue;
        };
        let mut line = String::new();
        if let Some(content) = map.get("content") {
            inline_text(content, &mut line);
        }
        // What a bookmark, image or file shows is in its props.
        for key in ["title", "description", "caption", "name", "url"] {
            if let Some(text) = map
                .get("props")
                .and_then(|p| p.get(key))
                .and_then(Value::as_str)
                && !text.is_empty()
                && !text.starts_with("attachment://")
            {
                line.push(' ');
                line.push_str(text);
            }
        }
        let line = line.trim();
        if !line.is_empty() {
            out.push_str(line);
            out.push('\n');
        }
        if let Some(children) = map.get("children") {
            collect(children, out);
        }
    }
}

/// Every string inside a JSON value, one per line.
/// One option of a select or multi-select column.
#[derive(Debug, PartialEq)]
pub struct OptionInfo {
    pub name: String,
    pub color: String,
    /// From a multi-select column: a tag of the row.
    pub tag: bool,
}

/// Option id → option, for the select and multi-select columns of a row's database.
pub type OptionNames = std::collections::HashMap<String, OptionInfo>;

/// The options of a database definition (`None`: not a database, no options).
pub fn option_names(database: Option<&Value>) -> OptionNames {
    let props = database.and_then(|d| d["properties"].as_array());
    let mut out = OptionNames::new();
    for prop in props.into_iter().flatten() {
        let tag = prop["type"] == "multiSelect";
        for o in prop["options"].as_array().into_iter().flatten() {
            if let (Some(id), Some(name)) = (o["id"].as_str(), o["name"].as_str()) {
                let color = o["color"].as_str().unwrap_or("gray").to_owned();
                out.insert(
                    id.to_owned(),
                    OptionInfo {
                        name: name.to_owned(),
                        color,
                        tag,
                    },
                );
            }
        }
    }
    out
}

/// A tag of the workspace's database rows, as the search lists it.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct RowTag {
    pub name: String,
    pub color: String,
}

/// The tags in use by the workspace's rows (not in the trash), each name once, by name.
pub fn tags(conn: &Connection, ws_id: &str) -> AppResult<Vec<RowTag>> {
    repository::row_tags(conn, ws_id)
}

/// Every string in `value`, an option id written as the option's name.
fn strings(value: &Value, names: &OptionNames, out: &mut String) {
    match value {
        Value::String(text) if !text.is_empty() => {
            out.push_str(names.get(text).map_or(text.as_str(), |o| o.name.as_str()));
            out.push('\n');
        }
        Value::Array(items) => items.iter().for_each(|item| strings(item, names, out)),
        Value::Object(map) => map.values().for_each(|item| strings(item, names, out)),
        _ => {}
    }
}

/// Plain text of a BlockNote document: every text run, table cell and code block, one block
/// per line. Tolerates any JSON.
pub fn block_text(content: &Value) -> String {
    let mut out = String::new();
    collect(content, &mut out);
    out
}

/// Puts the page's current text in the index, or takes it out while the page is in the trash.
/// `names` are the option names of the row's database, so a row is found by its tags' names.
pub fn index_page(
    conn: &Connection,
    ws_id: &str,
    page: &Page,
    names: &OptionNames,
) -> AppResult<()> {
    if page.trashed_at.is_some() {
        repository::put_tags(conn, ws_id, &page.id, &[])?;
        return repository::put(conn, ws_id, &page.id, None);
    }
    let mut tags: Vec<(&str, &str)> = Vec::new();
    for value in page.properties.values() {
        for id in value
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
        {
            if let Some(o) = names
                .get(id)
                .filter(|o| o.tag && !tags.iter().any(|(n, _)| *n == o.name))
            {
                tags.push((&o.name, &o.color));
            }
        }
    }
    repository::put_tags(conn, ws_id, &page.id, &tags)?;
    let mut body = block_text(&page.content);
    // A row is also found by what its cells say.
    for value in page.properties.values() {
        strings(value, names, &mut body);
    }
    repository::put(conn, ws_id, &page.id, Some((&page.title, &body)))
}

/// Drops the rows of pages that are no longer indexed at all.
pub fn prune(conn: &Connection, ws_id: &str) -> AppResult<()> {
    repository::prune(conn, ws_id)
}

/// Forgets the text of every page of a workspace.
pub fn drop_index(conn: &Connection, ws_id: &str) -> AppResult<()> {
    repository::remove_workspace(conn, ws_id)
}

pub fn remove_page(conn: &Connection, ws_id: &str, page_id: &str) -> AppResult<()> {
    repository::put_tags(conn, ws_id, page_id, &[])?;
    repository::put(conn, ws_id, page_id, None)
}

/// About `SNIPPET_RADIUS` characters on each side of the first match in `body`, on one line.
fn snippet(body: &str, needle: &str) -> String {
    let chars: Vec<char> = body.chars().collect();
    let lower: Vec<char> = body.to_lowercase().chars().collect();
    let needle: Vec<char> = needle.to_lowercase().chars().collect();
    // Lowercasing can change the length of exotic text; then there is no safe position.
    if needle.is_empty() || lower.len() != chars.len() {
        return String::new();
    }
    let Some(at) = lower
        .windows(needle.len())
        .position(|w| w == needle.as_slice())
    else {
        return String::new();
    };
    let start = at.saturating_sub(SNIPPET_RADIUS);
    let end = (at + needle.len() + SNIPPET_RADIUS).min(chars.len());
    let text: String = chars[start..end].iter().collect();
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Pages of `ws_id` that are not in the trash, whose title or body contains `query`
/// (case-insensitive substring) and that carry every tag in `tag_ids`. An empty query lists
/// the pages with those tags; with no tags either, nothing. Title matches come first, then
/// the most recently edited. At most `MAX_HITS`.
pub fn search(
    conn: &Connection,
    ws_id: &str,
    query: &str,
    tag_ids: &[String],
) -> AppResult<Vec<SearchHit>> {
    let query = query.trim();
    if query.is_empty() && tag_ids.is_empty() {
        return Ok(Vec::new());
    }
    let text = (!query.is_empty()).then_some(query);
    let needle = query.to_lowercase();

    let mut hits: Vec<(bool, SearchHit)> = Vec::new();
    for row in repository::find(conn, ws_id, text, tag_ids, SCAN_LIMIT)? {
        let Ok(page) = pages::get_meta(conn, &row.page_id) else {
            continue;
        };
        let in_title = text.is_some() && row.title.to_lowercase().contains(&needle);
        hits.push((
            in_title,
            SearchHit {
                page,
                snippet: snippet(&row.body, query),
            },
        ));
    }
    hits.sort_by(|(a_title, a), (b_title, b)| {
        b_title
            .cmp(a_title)
            .then(b.page.updated_at.cmp(&a.page.updated_at))
            .then(a.page.id.cmp(&b.page.id))
    });
    Ok(hits
        .into_iter()
        .take(MAX_HITS)
        .map(|(_, hit)| hit)
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::{pages, workspaces};
    use crate::shared::db;
    use rusqlite::Connection;
    use serde_json::json;
    use std::path::Path;

    fn setup() -> (Connection, tempfile::TempDir, String) {
        let dir = tempfile::tempdir().unwrap();
        let conn = db::open_in_memory().unwrap();
        workspaces::store::init(dir.path(), "Personal").unwrap();
        workspaces::reindex_all(&conn, dir.path()).unwrap();
        let ws = workspaces::list(&conn).unwrap()[0].id.clone();
        (conn, dir, ws)
    }

    fn para(text: &str) -> serde_json::Value {
        json!({ "id": "b", "type": "paragraph", "content": [{ "type": "text", "text": text, "styles": {} }], "children": [] })
    }

    /// A page with a title and one paragraph.
    fn page(conn: &Connection, notes: &Path, ws: &str, title: &str, body: &str) -> String {
        let id = pages::create(conn, notes, ws, None).unwrap().id;
        pages::rename(conn, notes, &id, title).unwrap();
        pages::save_content(conn, notes, &id, json!([para(body)])).unwrap();
        id
    }

    fn ids(conn: &Connection, ws: &str, query: &str, tag_ids: &[String]) -> Vec<String> {
        search(conn, ws, query, tag_ids)
            .unwrap()
            .into_iter()
            .map(|hit| hit.page.id)
            .collect()
    }

    #[test]
    fn block_text_collects_runs_tables_code_and_nested_children_and_ignores_non_blocks() {
        let doc = json!([
            { "type": "heading", "content": [{ "type": "text", "text": "Install ", "styles": {} }, { "type": "text", "text": "Rust", "styles": { "bold": true } }],
              "children": [{ "type": "paragraph", "content": [{ "type": "link", "href": "https://x", "content": [{ "type": "text", "text": "the docs", "styles": {} }] }], "children": [] }] },
            { "type": "codeBlock", "content": [{ "type": "text", "text": "cargo build\ncargo test", "styles": {} }] },
            { "type": "table", "content": { "type": "tableContent", "rows": [{ "cells": [
                { "type": "tableCell", "content": [{ "type": "text", "text": "cell A", "styles": {} }] },
                [{ "type": "text", "text": "cell B", "styles": {} }]
            ] }] } },
            { "type": "bookmark", "props": { "url": "https://example.com", "title": "Example site" } },
            { "type": "paragraph", "content": "plain string" },
            42, null, "loose", { "no": "type" }
        ]);
        let text = block_text(&doc);
        for part in [
            "Install Rust",
            "the docs",
            "cargo build\ncargo test",
            "cell A",
            "cell B",
            "Example site",
            "https://example.com",
            "plain string",
        ] {
            assert!(text.contains(part), "{part:?} missing from {text:?}");
        }
        assert_eq!(block_text(&json!({ "not": "an array" })), "");
        assert_eq!(block_text(&json!(null)), "");
    }

    #[test]
    fn finds_a_page_by_title_and_by_body_and_ranks_title_first() {
        let (conn, dir, ws) = setup();
        let in_body = page(
            &conn,
            dir.path(),
            &ws,
            "Notes",
            "how to deploy with docker compose",
        );
        let in_title = page(
            &conn,
            dir.path(),
            &ws,
            "Docker cheat sheet",
            "nothing relevant",
        );
        page(&conn, dir.path(), &ws, "Other", "unrelated");

        assert_eq!(
            ids(&conn, &ws, "docker", &[]),
            vec![in_title, in_body.clone()]
        );
        let hit = &search(&conn, &ws, "compose", &[]).unwrap()[0];
        assert_eq!(hit.page.id, in_body);
        assert!(hit.snippet.contains("compose"), "{:?}", hit.snippet);
        assert_eq!(ids(&conn, &ws, "DOCKER", &[]).len(), 2);
        assert!(ids(&conn, &ws, "kubernetes", &[]).is_empty());
    }

    #[test]
    fn korean_substrings_match() {
        let (conn, dir, ws) = setup();
        let id = page(
            &conn,
            dir.path(),
            &ws,
            "쿠버네티스 배포 팁",
            "서비스를 무중단으로 배포하는 방법",
        );
        for query in ["배포", "네티", "팁", "쿠버네티스", "무중단으로", "법"] {
            assert_eq!(ids(&conn, &ws, query, &[]), vec![id.clone()], "{query}");
        }
        assert!(ids(&conn, &ws, "도커", &[]).is_empty());
    }

    #[test]
    fn operators_quotes_and_emoji_are_treated_as_text() {
        let (conn, dir, ws) = setup();
        let id = page(
            &conn,
            dir.path(),
            &ws,
            "Rice 🍚 bowl",
            r#"say "hello" and a OR b, 100% NEAR(x y) c* -d"#,
        );
        for query in [
            "\"",
            "*",
            "NEAR(",
            "a OR b",
            "🍚",
            "가",
            "%",
            "_",
            "\"hello\"",
            "c*",
            "-d",
            "AND",
            "(",
            "100%",
            "'",
            "\\",
        ] {
            let result = search(&conn, &ws, query, &[]);
            assert!(result.is_ok(), "{query:?}: {result:?}");
        }
        assert_eq!(ids(&conn, &ws, "\"hello\"", &[]), vec![id.clone()]);
        assert_eq!(ids(&conn, &ws, "a OR b", &[]), vec![id.clone()]);
        assert_eq!(ids(&conn, &ws, "🍚", &[]), vec![id.clone()]);
        assert_eq!(ids(&conn, &ws, "100%", &[]), vec![id]);
        // `%` and `_` are not wildcards.
        assert!(ids(&conn, &ws, "h_llo", &[]).is_empty());
        assert!(ids(&conn, &ws, "z%", &[]).is_empty());
    }

    #[test]
    fn trashed_pages_and_other_workspaces_are_excluded() {
        let (conn, dir, ws) = setup();
        let other = workspaces::create(&conn, dir.path(), "Work").unwrap().id;
        let here = page(&conn, dir.path(), &ws, "shared word", "x");
        page(&conn, dir.path(), &other, "shared word", "x");
        let gone = page(&conn, dir.path(), &ws, "shared word too", "x");
        pages::trash(&conn, dir.path(), &gone).unwrap();

        assert_eq!(ids(&conn, &ws, "shared", &[]), vec![here]);
    }

    #[test]
    fn the_index_follows_save_rename_trash_restore_and_purge() {
        let (conn, dir, ws) = setup();
        let id = page(&conn, dir.path(), &ws, "First title", "first body");
        pages::rename(&conn, dir.path(), &id, "Second title").unwrap();
        pages::save_content(&conn, dir.path(), &id, json!([para("second body")])).unwrap();
        assert!(ids(&conn, &ws, "first", &[]).is_empty());
        assert_eq!(ids(&conn, &ws, "second body", &[]), vec![id.clone()]);

        pages::trash(&conn, dir.path(), &id).unwrap();
        assert!(ids(&conn, &ws, "second", &[]).is_empty());
        pages::restore(&conn, dir.path(), &id).unwrap();
        assert_eq!(ids(&conn, &ws, "second", &[]), vec![id.clone()]);
        pages::trash(&conn, dir.path(), &id).unwrap();
        pages::purge(&conn, dir.path(), &id).unwrap();
        let rows: i64 = conn
            .query_row("SELECT count(*) FROM page_text", [], |r| r.get(0))
            .unwrap();
        assert_eq!(rows, 0);
    }

    #[test]
    fn reindex_rebuilds_the_text_index() {
        let (conn, dir, ws) = setup();
        let id = page(&conn, dir.path(), &ws, "Findable", "needle in the body");
        let fresh = db::open_in_memory().unwrap();
        workspaces::reindex_all(&fresh, dir.path()).unwrap();
        assert_eq!(ids(&fresh, &ws, "needle", &[]), vec![id.clone()]);
        // Reindexing twice does not duplicate rows.
        workspaces::reindex_all(&fresh, dir.path()).unwrap();
        assert_eq!(ids(&fresh, &ws, "Findable", &[]), vec![id]);
    }
}
