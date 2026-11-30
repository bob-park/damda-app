//! Notion JSON in, Damda JSON out. Pure: no network, no files, no SQL, no `tauri`.
//! Whatever has no equivalent keeps its text and leaves a note; nothing is dropped silently.

use serde_json::{Value, json};

/// What was approximated while converting one page, in the order met.
#[derive(Debug, Default, PartialEq)]
pub struct Notes(pub Vec<String>);

impl Notes {
    /// The same note is kept once per page.
    pub fn add(&mut self, note: impl Into<String>) {
        let note = note.into();
        if !self.0.contains(&note) {
            self.0.push(note);
        }
    }
}

/// Set on a media block whose file Notion hosts: its URL expires, so the import must
/// download it and replace the URL. Removed before the page is written.
pub const DOWNLOAD: &str = "notionDownload";

const COLORS: [&str; 9] = [
    "gray", "brown", "orange", "yellow", "green", "blue", "purple", "pink", "red",
];
/// The colors the app has a callout for.
const CALLOUT_COLORS: [&str; 6] = ["yellow", "blue", "green", "orange", "red", "gray"];

fn hyphenate(hex: &str) -> String {
    format!(
        "{}-{}-{}-{}-{}",
        &hex[..8],
        &hex[8..12],
        &hex[12..16],
        &hex[16..20],
        &hex[20..]
    )
}

/// The page a Notion link points at: a `notion.so` / `notion.site` address or a bare `/<id>`.
/// The id is the last 32 hex digits of the path.
pub fn page_id_of_link(href: &str) -> Option<String> {
    let path = match href.strip_prefix('/') {
        Some(path) => path,
        None => {
            let rest = href.strip_prefix("https://")?;
            let (host, path) = rest.split_once('/')?;
            let ours = ["notion.so", "notion.site"]
                .iter()
                .any(|d| host == *d || host.ends_with(&format!(".{d}")));
            if !ours {
                return None;
            }
            path
        }
    };
    // A page opened beside its database (`?p=<page>`) is that page, not the database.
    let peek = path.split_once('?').and_then(|(_, query)| {
        query
            .split(['&', '#'])
            .find_map(|pair| pair.strip_prefix("p="))
    });
    let path = match peek {
        Some(page) => page.to_owned(),
        None => path.split(['?', '#']).next()?.to_owned(),
    }
    .replace('-', "");
    let tail = path.get(path.len().checked_sub(32)?..)?;
    tail.chars()
        .all(|c| c.is_ascii_hexdigit())
        .then(|| hyphenate(&tail.to_ascii_lowercase()))
}

fn page_link(id: &str) -> String {
    format!("damda://page/{id}")
}

fn styled(text: &str, styles: Value) -> Value {
    json!({ "type": "text", "text": text, "styles": styles })
}

/// Notion rich text → BlockNote inline content.
pub fn inline(rich_text: &Value) -> Value {
    let mut out = Vec::new();
    for item in rich_text.as_array().into_iter().flatten() {
        let text = item["plain_text"].as_str().unwrap_or_default();
        let mut styles = serde_json::Map::new();
        let notes = &item["annotations"];
        for (from, to) in [
            ("bold", "bold"),
            ("italic", "italic"),
            ("strikethrough", "strike"),
            ("underline", "underline"),
            ("code", "code"),
        ] {
            if notes[from] == true {
                styles.insert(to.into(), json!(true));
            }
        }
        if let Some(color) = notes["color"].as_str() {
            let (name, key) = match color.strip_suffix("_background") {
                Some(name) => (name, "backgroundColor"),
                None => (color, "textColor"),
            };
            if COLORS.contains(&name) {
                styles.insert(key.into(), json!(name));
            }
        }
        if item["type"] == "equation" {
            styles.insert("code".into(), json!(true));
        }
        // A mention of a page, or a link to one, becomes a link to the same page here.
        let mention = &item["mention"];
        let target = ["page", "database"]
            .iter()
            .find_map(|kind| mention[*kind]["id"].as_str().map(page_link))
            .or_else(|| {
                let href = item["href"].as_str().filter(|_| item["type"] == "text")?;
                Some(page_id_of_link(href).map_or_else(|| href.to_owned(), |id| page_link(&id)))
            });
        let text = styled(text, Value::Object(styles));
        out.push(match target {
            Some(href) => json!({ "type": "link", "href": href, "content": [text] }),
            None => text,
        });
    }
    Value::Array(out)
}

pub fn plain(rich_text: &Value) -> String {
    rich_text
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|item| item["plain_text"].as_str())
        .collect()
}

/// The languages the editor's code block lists (`@blocknote/code-block` 0.57), with the names
/// it also accepts. The editor refuses to open a page whose code block names any other.
const LANGUAGES: &[(&str, &[&str])] = &[
    ("text", &["plain text", "txt", "plain"]),
    ("c", &[]),
    ("cpp", &["c++"]),
    ("css", &[]),
    ("glsl", &[]),
    ("graphql", &["gql"]),
    ("haml", &[]),
    ("html", &[]),
    ("java", &[]),
    ("javascript", &["js"]),
    ("json", &[]),
    ("jsonc", &[]),
    ("jsonl", &[]),
    ("jsx", &[]),
    ("julia", &["jl"]),
    ("less", &[]),
    ("markdown", &["md"]),
    ("mdx", &[]),
    ("php", &[]),
    ("postcss", &[]),
    ("pug", &["jade"]),
    ("python", &["py"]),
    ("r", &[]),
    ("regexp", &["regex"]),
    ("sass", &[]),
    ("scss", &[]),
    ("shellscript", &["shell", "bash", "sh", "zsh"]),
    ("sql", &[]),
    ("svelte", &[]),
    ("typescript", &["ts"]),
    ("vue", &[]),
    ("vue-html", &[]),
    ("wasm", &["webassembly"]),
    ("wgsl", &[]),
    ("xml", &[]),
    ("yaml", &["yml"]),
    ("tsx", &["typescriptreact"]),
    ("haskell", &["hs"]),
    ("csharp", &["c#", "cs"]),
    ("latex", &[]),
    ("lua", &[]),
    ("mermaid", &["mmd"]),
    ("ruby", &["rb"]),
    ("rust", &["rs"]),
    ("scala", &[]),
    ("swift", &[]),
    ("kotlin", &["kt", "kts"]),
    ("objective-c", &["objc"]),
];

/// A Notion code language as one the editor lists; any other becomes plain text and is noted.
fn language(notion: &str, notes: &mut Notes) -> &'static str {
    let wanted = notion.to_lowercase();
    let found = LANGUAGES
        .iter()
        .find(|(key, aliases)| *key == wanted || aliases.contains(&wanted.as_str()));
    match found {
        Some((key, _)) => key,
        None => {
            notes.add(format!("code language “{notion}” → text"));
            "text"
        }
    }
}

/// A media block: the file's URL, a name for it, and whether Notion hosts it.
fn media(kind: &str, body: &Value) -> Value {
    let hosted = body["file"]["url"].as_str();
    let url = hosted
        .or(body["external"]["url"].as_str())
        .unwrap_or_default();
    let from_url = url
        .split(['?', '#'])
        .next()
        .and_then(|u| u.rsplit('/').next())
        .unwrap_or_default();
    let mut props = json!({ "url": url, "name": body["name"].as_str().unwrap_or(from_url), "caption": plain(&body["caption"]) });
    if hosted.is_some() {
        props[DOWNLOAD] = json!(true);
    }
    json!({ "type": kind, "props": props, "children": [] })
}

/// One Notion block → BlockNote blocks (usually one). `children` are its children, already
/// converted. A block type without an equivalent keeps its text as a paragraph and is noted.
pub fn block(block: &Value, children: Vec<Value>, notes: &mut Notes) -> Vec<Value> {
    let kind = block["type"].as_str().unwrap_or_default();
    let body = &block[kind];
    let id = block["id"].as_str().unwrap_or_default();
    let text = |name: &str, props: Option<Value>, children: Vec<Value>| {
        let mut out =
            json!({ "type": name, "content": inline(&body["rich_text"]), "children": children });
        if let Some(props) = props {
            out["props"] = props;
        }
        out
    };
    // A block that cannot hold children: they follow it instead.
    let leaf = |mut out: Value, children: Vec<Value>| {
        out["children"] = json!([]);
        let mut all = vec![out];
        all.extend(children);
        all
    };
    match kind {
        "paragraph" => vec![text("paragraph", None, children)],
        "heading_1" | "heading_2" | "heading_3" | "heading_4" => {
            let level = kind[8..].parse::<u8>().unwrap_or(3).min(3);
            let mut props = json!({ "level": level });
            if body["is_toggleable"] == true {
                props["isToggleable"] = json!(true);
            }
            vec![text("heading", Some(props), children)]
        }
        "bulleted_list_item" => vec![text("bulletListItem", None, children)],
        "numbered_list_item" => vec![text("numberedListItem", None, children)],
        "toggle" => vec![text("toggleListItem", None, children)],
        "quote" => vec![text("quote", None, children)],
        "to_do" => vec![text(
            "checkListItem",
            Some(json!({ "checked": body["checked"] == true })),
            children,
        )],
        "code" => {
            let code = json!({ "type": "codeBlock", "props": { "language": language(body["language"].as_str().unwrap_or("plain text"), notes) },
                "content": [styled(&plain(&body["rich_text"]), json!({}))] });
            leaf(code, children)
        }
        "callout" => {
            let color = body["color"]
                .as_str()
                .unwrap_or_default()
                .trim_end_matches("_background");
            let props = json!({
                "emoji": body["icon"]["emoji"].as_str().unwrap_or("💡"),
                "color": if CALLOUT_COLORS.contains(&color) { color } else { "yellow" },
            });
            // A callout holds one line of text here; what Notion nested inside it follows it.
            leaf(text("callout", Some(props), vec![]), children)
        }
        "image" | "video" | "audio" => leaf(media(kind, body), children),
        "file" | "pdf" => leaf(media("file", body), children),
        "bookmark" | "embed" | "link_preview" => leaf(
            json!({ "type": "bookmark", "props": { "url": body["url"].as_str().unwrap_or_default() } }),
            children,
        ),
        "table_of_contents" => leaf(json!({ "type": "toc" }), children),
        "divider" => leaf(json!({ "type": "divider" }), children),
        "column_list" => vec![json!({ "type": "columnList", "children": children })],
        "column" => vec![json!({ "type": "column", "children": children })],
        "table_row" => {
            let cells: Vec<Value> = body["cells"]
                .as_array()
                .into_iter()
                .flatten()
                .map(inline)
                .collect();
            vec![json!({ "type": "tableRow", "cells": cells })]
        }
        "table" => {
            let rows: Vec<Value> = children
                .iter()
                .map(|row| json!({ "cells": row["cells"] }))
                .collect();
            vec![
                json!({ "type": "table", "content": { "type": "tableContent", "rows": rows }, "children": [] }),
            ]
        }
        "child_page" => {
            vec![json!({ "type": "subPage", "props": { "pageId": id }, "children": [] })]
        }
        "child_database" => {
            vec![json!({ "type": "database", "props": { "pageId": id }, "children": [] })]
        }
        "link_to_page" => {
            let target = body["page_id"]
                .as_str()
                .or(body["database_id"].as_str())
                .unwrap_or_default();
            vec![json!({ "type": "subPage", "props": { "pageId": target }, "children": [] })]
        }
        "synced_block" => children,
        "equation" => {
            notes.add(kind);
            let expression = styled(
                body["expression"].as_str().unwrap_or_default(),
                json!({ "code": true }),
            );
            vec![json!({ "type": "paragraph", "content": [expression], "children": children })]
        }
        _ => {
            notes.add(kind);
            let content = inline(&body["rich_text"]);
            if content.as_array().is_some_and(|c| c.is_empty()) {
                return children;
            }
            vec![json!({ "type": "paragraph", "content": content, "children": children })]
        }
    }
}

/// Unix milliseconds of an ISO time in UTC (`2020-03-17T19:10:04.968Z`), as the API sends them.
pub fn millis(iso: &str) -> Option<i64> {
    let num = |range: std::ops::Range<usize>| iso.get(range)?.parse::<i64>().ok();
    let (y, m, d) = (num(0..4)?, num(5..7)?, num(8..10)?);
    let (h, min, sec) = (num(11..13)?, num(14..16)?, num(17..19)?);
    let ms = iso
        .get(19..)?
        .strip_prefix('.')
        .and_then(|f| f.get(..3)?.parse::<i64>().ok())
        .unwrap_or(0);
    // Days from 1970-01-01 (Howard Hinnant's civil-from-days, inverted).
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y.rem_euclid(400);
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    let days = era * 146_097 + yoe * 365 + yoe / 4 - yoe / 100 + doy - 719_468;
    Some((((days * 24 + h) * 60 + min) * 60 + sec) * 1000 + ms)
}

fn options(list: &Value) -> Value {
    let out: Vec<Value> = list
        .as_array()
        .into_iter()
        .flatten()
        .map(|o| {
            let color = o["color"]
                .as_str()
                .filter(|c| COLORS.contains(c))
                .unwrap_or("gray");
            json!({ "id": o["id"], "name": o["name"], "color": color })
        })
        .collect();
    Value::Array(out)
}

/// A data source's schema → property definitions. The title comes first; the rest follow in
/// name order. A type without an equivalent becomes text and is noted.
pub fn properties(schema: &Value, notes: &mut Notes) -> Vec<Value> {
    let mut out = vec![json!({ "id": "title", "name": "Title", "type": "title" })];
    for (name, prop) in schema.as_object().into_iter().flatten() {
        let kind = prop["type"].as_str().unwrap_or_default();
        let mut def = json!({ "id": prop["id"], "name": name });
        def["type"] = json!(match kind {
            "title" => {
                out[0]["name"] = json!(name);
                continue;
            }
            "multi_select" => "multiSelect",
            "select" | "status" => "select",
            "date" | "created_time" | "last_edited_time" => "date",
            "checkbox" => "checkbox",
            "url" => "url",
            "rich_text" | "number" | "email" | "phone_number" | "people" | "created_by"
            | "last_edited_by" | "unique_id" => "text",
            other => {
                notes.add(format!("property “{name}” ({other}) → text"));
                "text"
            }
        });
        if matches!(kind, "select" | "status" | "multi_select") {
            def["options"] = options(&prop[kind]["options"]);
        }
        out.push(def);
    }
    out
}

fn day(value: &Value) -> Option<&str> {
    value.as_str()?.get(..10)
}

/// A value of any Notion type as the text a person would read.
fn as_text(kind: &str, value: &Value) -> String {
    match kind {
        "rich_text" | "title" => plain(value),
        "people" | "files" => {
            let names: Vec<&str> = value
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|p| p["name"].as_str())
                .collect();
            names.join(", ")
        }
        "created_by" | "last_edited_by" => value["name"].as_str().unwrap_or_default().to_owned(),
        "unique_id" => match (value["prefix"].as_str(), &value["number"]) {
            (Some(prefix), n) if !n.is_null() => format!("{prefix}-{n}"),
            (_, n) if !n.is_null() => n.to_string(),
            _ => String::new(),
        },
        // A formula or rollup wraps a value of another type.
        "formula" | "rollup" => value["type"]
            .as_str()
            .map(|inner| as_text(inner, &value[inner]))
            .unwrap_or_default(),
        "date" => [day(&value["start"]), day(&value["end"])]
            .into_iter()
            .flatten()
            .collect::<Vec<_>>()
            .join(" → "),
        "array" => value
            .as_array()
            .into_iter()
            .flatten()
            .map(|v| {
                as_text(
                    v["type"].as_str().unwrap_or_default(),
                    &v[v["type"].as_str().unwrap_or_default()],
                )
            })
            .collect::<Vec<_>>()
            .join(", "),
        // Ids of other pages mean nothing as text.
        "relation" => String::new(),
        _ => match value {
            Value::String(s) => s.clone(),
            Value::Number(n) => n.to_string(),
            Value::Bool(b) => b.to_string(),
            _ => String::new(),
        },
    }
}

/// A row's title and its values by property id. Empty values are left out.
pub fn row(page: &Value, defs: &[Value]) -> (String, serde_json::Map<String, Value>) {
    let mut title = String::new();
    let mut values = serde_json::Map::new();
    for prop in page["properties"]
        .as_object()
        .into_iter()
        .flat_map(|props| props.values())
    {
        let kind = prop["type"].as_str().unwrap_or_default();
        let value = &prop[kind];
        if kind == "title" {
            title = plain(value);
            continue;
        }
        let Some(def) = defs.iter().find(|d| d["id"] == prop["id"]) else {
            continue;
        };
        let converted = match def["type"].as_str().unwrap_or_default() {
            "select" => value["id"].clone(),
            "multiSelect" => Value::Array(
                value
                    .as_array()
                    .into_iter()
                    .flatten()
                    .map(|o| o["id"].clone())
                    .collect(),
            ),
            "checkbox" => value.clone(),
            "date" => {
                // A date property holds {start, end}; a created/edited time is the time itself.
                let (start, end) = if value.is_object() {
                    (day(&value["start"]), day(&value["end"]))
                } else {
                    (day(value), None)
                };
                match (start, end) {
                    (Some(start), Some(end)) => json!({ "start": start, "end": end }),
                    (Some(start), None) => json!({ "start": start }),
                    _ => Value::Null,
                }
            }
            _ => json!(as_text(kind, value)),
        };
        let empty = match &converted {
            Value::Null => true,
            Value::String(s) => s.is_empty(),
            Value::Array(a) => a.is_empty(),
            _ => false,
        };
        if !empty {
            values.insert(def["id"].as_str().unwrap_or_default().to_owned(), converted);
        }
    }
    (title, values)
}

/// The definition a view refers to, by Notion property id or by name.
fn find<'a>(defs: &'a [Value], reference: &Value) -> Option<&'a Value> {
    defs.iter()
        .find(|d| d["id"] == *reference || d["name"] == *reference)
}

/// One condition of a Notion filter → a Damda filter, when the operator has an equivalent.
fn condition(cond: &Value, defs: &[Value]) -> Option<Value> {
    let def = find(defs, &cond["property"])?;
    let (op, value) = cond
        .as_object()?
        .iter()
        .find(|(k, v)| *k != "property" && v.is_object())
        .and_then(|(_, v)| v.as_object()?.iter().next())?;
    let kind = def["type"].as_str()?;
    let option = |name: &Value| {
        let list = def["options"].as_array()?;
        list.iter()
            .find(|o| o["name"] == *name)
            .map(|o| o["id"].clone())
    };
    let (op, value) = match (kind, op.as_str()) {
        (_, "is_empty") => ("isEmpty", None),
        (_, "is_not_empty") => ("isNotEmpty", None),
        ("checkbox", "equals") => (
            if *value == true {
                "checked"
            } else {
                "unchecked"
            },
            None,
        ),
        ("checkbox", "does_not_equal") => (
            if *value == true {
                "unchecked"
            } else {
                "checked"
            },
            None,
        ),
        ("select", "equals") => ("is", Some(option(value)?)),
        ("select", "does_not_equal") => ("isNot", Some(option(value)?)),
        ("multiSelect", "contains") => ("contains", Some(option(value)?)),
        ("multiSelect", "does_not_contain") => ("notContains", Some(option(value)?)),
        ("date", "equals") => ("is", Some(json!(day(value)?))),
        ("date", "before") => ("before", Some(json!(day(value)?))),
        ("date", "after") => ("after", Some(json!(day(value)?))),
        ("title" | "text" | "url", "contains") => ("contains", Some(value.clone())),
        ("title" | "text" | "url", "does_not_contain") => ("notContains", Some(value.clone())),
        _ => return None,
    };
    let mut out = json!({ "propertyId": def["id"], "op": op });
    if let Some(value) = value {
        out["value"] = value;
    }
    Some(out)
}

/// A Notion view → a Damda view. A layout Damda does not have becomes a table; a filter or
/// sort that cannot be expressed is left out. Both are noted. Field names inside a view were
/// taken from the documentation, not from a live answer: every lookup tolerates absence.
pub fn view(view: &Value, defs: &[Value], notes: &mut Notes) -> Option<Value> {
    let name = view["name"].as_str().unwrap_or_default();
    let config = &view["configuration"];
    let kind = match view["type"]
        .as_str()
        .or(config["type"].as_str())
        .unwrap_or("table")
    {
        kind @ ("table" | "list" | "board") => kind,
        other => {
            notes.add(format!("view “{name}”: {other} → table"));
            "table"
        }
    };
    let visible: Vec<Value> = defs.iter().map(|d| d["id"].clone()).collect();
    let mut out = json!({ "id": view["id"], "name": name, "type": kind, "visible": visible, "filters": [], "sorts": [] });

    let filter = if view["filter"].is_null() {
        &config["filter"]
    } else {
        &view["filter"]
    };
    if filter.is_object() {
        // A flat "and" (or a single condition) is all Damda's filters can say.
        let single = [filter.clone()];
        let conditions = filter["and"].as_array().map_or(&single[..], Vec::as_slice);
        let converted: Vec<Value> = conditions
            .iter()
            .filter_map(|c| condition(c, defs))
            .collect();
        if converted.len() != conditions.len() {
            notes.add(format!("view “{name}”: a filter was left out"));
        }
        out["filters"] = Value::Array(converted);
    }
    let sorts = if view["sorts"].is_null() {
        &config["sorts"]
    } else {
        &view["sorts"]
    };
    for sort in sorts.as_array().into_iter().flatten() {
        match find(defs, &sort["property"]) {
            Some(def) => {
                let direction = if sort["direction"] == "descending" {
                    "desc"
                } else {
                    "asc"
                };
                out["sorts"]
                    .as_array_mut()?
                    .push(json!({ "propertyId": def["id"], "direction": direction }));
            }
            None => notes.add(format!("view “{name}”: a sort was left out")),
        }
    }
    if kind == "board" {
        let group = &config["group_by"];
        let wanted = [
            &group["property"],
            &group["property_id"],
            &group["property_name"],
        ]
        .into_iter()
        .find_map(|r| find(defs, r));
        let select = |d: &&Value| d["type"] == "select";
        match wanted.filter(select) {
            Some(def) => out["groupBy"] = def["id"].clone(),
            None => {
                if let Some(def) = defs.iter().find(select) {
                    out["groupBy"] = def["id"].clone();
                    let by = def["name"].as_str().unwrap_or_default();
                    notes.add(format!(
                        "view “{name}”: grouped by “{by}” (its grouping could not be read)"
                    ));
                }
            }
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    const PAGE: &str = "0b6f1a52-3c4d-4e5f-8a9b-0c1d2e3f4a5b";

    fn text(s: &str) -> Value {
        json!({ "type": "text", "text": { "content": s, "link": null }, "plain_text": s, "href": null,
            "annotations": { "bold": false, "italic": false, "strikethrough": false, "underline": false, "code": false, "color": "default" } })
    }

    fn nblock(kind: &str, body: Value) -> Value {
        json!({ "object": "block", "id": "b1", "type": kind, "has_children": false, kind: body })
    }

    fn one(kind: &str, body: Value) -> Value {
        let mut notes = Notes::default();
        let mut out = block(&nblock(kind, body), vec![], &mut notes);
        assert_eq!(notes, Notes::default(), "unexpected notes");
        assert_eq!(out.len(), 1);
        out.remove(0)
    }

    #[test]
    fn paragraph_with_every_annotation_and_a_link() {
        let rich = json!([
            text("plain "),
            { "type": "text", "text": { "content": "styled", "link": null }, "plain_text": "styled", "href": null,
              "annotations": { "bold": true, "italic": true, "strikethrough": true, "underline": true, "code": true, "color": "red" } },
            { "type": "text", "text": { "content": "marked", "link": null }, "plain_text": "marked", "href": null,
              "annotations": { "bold": false, "italic": false, "strikethrough": false, "underline": false, "code": false, "color": "yellow_background" } },
            { "type": "text", "text": { "content": "site", "link": { "url": "https://example.com/a" } }, "plain_text": "site", "href": "https://example.com/a",
              "annotations": { "bold": true, "italic": false, "strikethrough": false, "underline": false, "code": false, "color": "default" } },
        ]);

        let out = one(
            "paragraph",
            json!({ "rich_text": rich, "color": "default" }),
        );

        assert_eq!(
            out,
            json!({ "type": "paragraph", "content": [
                { "type": "text", "text": "plain ", "styles": {} },
                { "type": "text", "text": "styled", "styles": { "bold": true, "italic": true, "strike": true, "underline": true, "code": true, "textColor": "red" } },
                { "type": "text", "text": "marked", "styles": { "backgroundColor": "yellow" } },
                { "type": "link", "href": "https://example.com/a", "content": [{ "type": "text", "text": "site", "styles": { "bold": true } }] },
            ], "children": [] })
        );
    }

    #[test]
    fn headings_lists_todo_toggle_keep_their_children() {
        let child = json!({ "type": "paragraph", "content": [], "children": [] });
        let mut notes = Notes::default();
        let conv = |kind: &str, body: Value, notes: &mut Notes| {
            block(&nblock(kind, body), vec![child.clone()], notes).remove(0)
        };

        let h = conv(
            "heading_2",
            json!({ "rich_text": [text("H")], "is_toggleable": true }),
            &mut notes,
        );
        assert_eq!(
            (h["type"].as_str(), &h["props"]),
            (
                Some("heading"),
                &json!({ "level": 2, "isToggleable": true })
            )
        );
        assert_eq!(h["children"], json!([child]));
        let h4 = conv("heading_4", json!({ "rich_text": [text("H")] }), &mut notes);
        assert_eq!(h4["props"]["level"], 3);

        for (from, to) in [
            ("bulleted_list_item", "bulletListItem"),
            ("numbered_list_item", "numberedListItem"),
            ("toggle", "toggleListItem"),
            ("quote", "quote"),
        ] {
            let b = conv(from, json!({ "rich_text": [text("x")] }), &mut notes);
            assert_eq!(
                (b["type"].as_str(), &b["children"]),
                (Some(to), &json!([child])),
                "{from}"
            );
        }
        let todo = conv(
            "to_do",
            json!({ "rich_text": [text("x")], "checked": true }),
            &mut notes,
        );
        assert_eq!(
            (todo["type"].as_str(), &todo["props"]),
            (Some("checkListItem"), &json!({ "checked": true }))
        );
        assert_eq!(notes, Notes::default());
    }

    #[test]
    fn code_block_maps_languages_and_keeps_text_verbatim() {
        let code = |lang: &str| {
            one(
                "code",
                json!({ "rich_text": [text("a  b\n\tc"), text(" d")], "language": lang, "caption": [] }),
            )
        };

        let b = code("yaml");
        assert_eq!(
            b,
            json!({ "type": "codeBlock", "props": { "language": "yaml" },
            "content": [{ "type": "text", "text": "a  b\n\tc d", "styles": {} }], "children": [] })
        );
        for (from, to) in [
            ("plain text", "text"),
            ("shell", "shellscript"),
            ("bash", "shellscript"),
            ("c++", "cpp"),
            ("c#", "csharp"),
            ("JavaScript", "javascript"),
            ("objective-c", "objective-c"),
            ("webassembly", "wasm"),
            ("markdown", "markdown"),
        ] {
            assert_eq!(code(from)["props"]["language"], to, "{from}");
        }
        // The editor refuses to open a page with a language it does not list: plain text, noted.
        let mut notes = Notes::default();
        let go = block(
            &nblock(
                "code",
                json!({ "rich_text": [text("x")], "language": "go" }),
            ),
            vec![],
            &mut notes,
        );
        assert_eq!(go[0]["props"]["language"], "text");
        assert_eq!(notes.0, vec!["code language “go” → text"]);
    }

    #[test]
    fn callout_bookmark_toc_divider_quote() {
        let callout = one(
            "callout",
            json!({ "rich_text": [text("note")], "icon": { "type": "emoji", "emoji": "🔥" }, "color": "red_background" }),
        );
        assert_eq!(callout["type"], "callout");
        assert_eq!(callout["props"], json!({ "emoji": "🔥", "color": "red" }));
        assert_eq!(callout["content"][0]["text"], "note");
        // No emoji, a color the app has no callout for: the defaults.
        let plain = one(
            "callout",
            json!({ "rich_text": [], "icon": null, "color": "purple_background" }),
        );
        assert_eq!(plain["props"], json!({ "emoji": "💡", "color": "yellow" }));

        for kind in ["bookmark", "embed", "link_preview"] {
            let b = one(kind, json!({ "url": "https://example.com", "caption": [] }));
            assert_eq!(
                b,
                json!({ "type": "bookmark", "props": { "url": "https://example.com" }, "children": [] }),
                "{kind}"
            );
        }
        assert_eq!(
            one("table_of_contents", json!({ "color": "gray" })),
            json!({ "type": "toc", "children": [] })
        );
        assert_eq!(
            one("divider", json!({})),
            json!({ "type": "divider", "children": [] })
        );
    }

    #[test]
    fn media_blocks_carry_the_url_and_say_when_it_must_be_downloaded() {
        let hosted = one(
            "image",
            json!({ "type": "file", "file": { "url": "https://files.notion/abc.png?sig=1", "expiry_time": "x" }, "caption": [text("shot")] }),
        );
        assert_eq!(
            hosted,
            json!({ "type": "image", "props": { "url": "https://files.notion/abc.png?sig=1", "name": "abc.png", "caption": "shot", DOWNLOAD: true }, "children": [] })
        );
        let external = one(
            "image",
            json!({ "type": "external", "external": { "url": "https://example.com/p.jpg" }, "caption": [] }),
        );
        assert_eq!(
            external["props"],
            json!({ "url": "https://example.com/p.jpg", "name": "p.jpg", "caption": "" })
        );

        let file = one(
            "file",
            json!({ "type": "file", "file": { "url": "https://files.notion/x/report.pdf" }, "name": "Report 2026.pdf", "caption": [] }),
        );
        assert_eq!(
            (file["type"].as_str(), file["props"]["name"].as_str()),
            (Some("file"), Some("Report 2026.pdf"))
        );
        assert_eq!(
            one(
                "pdf",
                json!({ "type": "external", "external": { "url": "https://e.com/a.pdf" }, "caption": [] })
            )["type"],
            "file"
        );
        assert_eq!(
            one(
                "video",
                json!({ "type": "external", "external": { "url": "https://e.com/a.mp4" }, "caption": [] })
            )["type"],
            "video"
        );
        assert_eq!(
            one(
                "audio",
                json!({ "type": "external", "external": { "url": "https://e.com/a.mp3" }, "caption": [] })
            )["type"],
            "audio"
        );
    }

    #[test]
    fn columns_and_tables() {
        let para = json!({ "type": "paragraph", "content": [], "children": [] });
        let mut notes = Notes::default();
        let col = block(&nblock("column", json!({})), vec![para.clone()], &mut notes).remove(0);
        assert_eq!(col, json!({ "type": "column", "children": [para] }));
        let list = block(
            &nblock("column_list", json!({})),
            vec![col.clone(), col.clone()],
            &mut notes,
        )
        .remove(0);
        assert_eq!(
            list,
            json!({ "type": "columnList", "children": [col, col] })
        );

        let row = |a: &str, b: &str| {
            block(
                &nblock("table_row", json!({ "cells": [[text(a)], [text(b)]] })),
                vec![],
                &mut Notes::default(),
            )
            .remove(0)
        };
        let table = block(
            &nblock(
                "table",
                json!({ "table_width": 2, "has_column_header": true }),
            ),
            vec![row("a", "b"), row("c", "d")],
            &mut notes,
        )
        .remove(0);
        assert_eq!(table["type"], "table");
        assert_eq!(table["content"]["type"], "tableContent");
        assert_eq!(
            table["content"]["rows"][1]["cells"][0],
            json!([{ "type": "text", "text": "c", "styles": {} }])
        );
        assert_eq!(table["content"]["rows"].as_array().unwrap().len(), 2);
        assert_eq!(notes, Notes::default());
    }

    #[test]
    fn subpage_database_and_link_blocks_point_at_the_notion_id() {
        let mut child = nblock("child_page", json!({ "title": "Sub" }));
        child["id"] = json!(PAGE);
        assert_eq!(
            block(&child, vec![], &mut Notes::default()),
            vec![json!({ "type": "subPage", "props": { "pageId": PAGE }, "children": [] })]
        );

        let mut db = nblock("child_database", json!({ "title": "Tips" }));
        db["id"] = json!(PAGE);
        assert_eq!(
            block(&db, vec![], &mut Notes::default()),
            vec![json!({ "type": "database", "props": { "pageId": PAGE }, "children": [] })]
        );

        let link = one(
            "link_to_page",
            json!({ "type": "page_id", "page_id": PAGE }),
        );
        assert_eq!(
            link,
            json!({ "type": "subPage", "props": { "pageId": PAGE }, "children": [] })
        );
    }

    #[test]
    fn page_links_and_mentions_become_page_links() {
        let compact = PAGE.replace('-', "");
        assert_eq!(
            page_id_of_link(&format!("https://www.notion.so/Some-Title-{compact}?pvs=4"))
                .as_deref(),
            Some(PAGE)
        );
        assert_eq!(
            page_id_of_link(&format!("/{compact}")).as_deref(),
            Some(PAGE)
        );
        assert_eq!(
            page_id_of_link(&format!("https://www.notion.so/ws/{compact}#{compact}")).as_deref(),
            Some(PAGE)
        );
        // Only Notion's own addresses: a 32-hex run elsewhere is somebody's hash.
        assert_eq!(
            page_id_of_link(&format!("https://example.com/{compact}")),
            None
        );
        assert_eq!(page_id_of_link("https://www.notion.so/pricing"), None);
        // A page opened beside its database: the page, not the database.
        let db = "1111111122224333844455555555555a";
        let peek = format!("https://www.notion.so/{db}?v=abc&p={compact}&pm=s");
        assert_eq!(page_id_of_link(&peek).as_deref(), Some(PAGE));

        let rich = json!([
            { "type": "text", "text": { "content": "see", "link": { "url": format!("/{compact}") } }, "plain_text": "see", "href": format!("/{compact}"),
              "annotations": { "bold": false, "italic": false, "strikethrough": false, "underline": false, "code": false, "color": "default" } },
            { "type": "mention", "mention": { "type": "page", "page": { "id": PAGE } }, "plain_text": "Other page", "href": "https://www.notion.so/x",
              "annotations": { "bold": false, "italic": false, "strikethrough": false, "underline": false, "code": false, "color": "default" } },
            { "type": "mention", "mention": { "type": "date", "date": { "start": "2026-11-30" } }, "plain_text": "2026-11-30", "href": null,
              "annotations": { "bold": false, "italic": false, "strikethrough": false, "underline": false, "code": false, "color": "default" } },
            { "type": "equation", "equation": { "expression": "e=mc^2" }, "plain_text": "e=mc^2", "href": null,
              "annotations": { "bold": false, "italic": false, "strikethrough": false, "underline": false, "code": false, "color": "default" } },
        ]);

        let href = format!("damda://page/{PAGE}");
        assert_eq!(
            inline(&rich),
            json!([
                { "type": "link", "href": href, "content": [{ "type": "text", "text": "see", "styles": {} }] },
                { "type": "link", "href": href, "content": [{ "type": "text", "text": "Other page", "styles": {} }] },
                { "type": "text", "text": "2026-11-30", "styles": {} },
                { "type": "text", "text": "e=mc^2", "styles": { "code": true } },
            ])
        );
        assert_eq!(plain(&rich), "seeOther page2026-11-30e=mc^2");
    }

    #[test]
    fn an_unknown_block_keeps_its_text_and_is_noted() {
        let mut notes = Notes::default();
        let out = block(
            &nblock("hologram", json!({ "rich_text": [text("still here")] })),
            vec![],
            &mut notes,
        );
        assert_eq!(
            out,
            vec![
                json!({ "type": "paragraph", "content": [{ "type": "text", "text": "still here", "styles": {} }], "children": [] })
            ]
        );
        assert_eq!(notes.0, vec!["hologram"]);

        // Nothing to show at all: no empty paragraph, but still a note.
        assert!(block(&nblock("breadcrumb", json!({})), vec![], &mut notes).is_empty());
        let eq = block(
            &nblock("equation", json!({ "expression": "x^2" })),
            vec![],
            &mut notes,
        );
        assert_eq!(
            eq[0]["content"],
            json!([{ "type": "text", "text": "x^2", "styles": { "code": true } }])
        );
        assert_eq!(notes.0, vec!["hologram", "breadcrumb", "equation"]);
    }

    #[test]
    fn synced_block_is_replaced_by_its_children() {
        let a = json!({ "type": "paragraph", "content": [], "children": [] });
        let mut notes = Notes::default();
        assert_eq!(
            block(
                &nblock("synced_block", json!({ "synced_from": null })),
                vec![a.clone(), a.clone()],
                &mut notes
            ),
            vec![a.clone(), a]
        );
        assert_eq!(notes, Notes::default());
    }

    fn schema() -> Value {
        json!({
            "Name": { "id": "title", "name": "Name", "type": "title", "title": {} },
            "Tags": { "id": "tg", "name": "Tags", "type": "multi_select", "multi_select": { "options": [
                { "id": "o1", "name": "linux", "color": "blue" }, { "id": "o2", "name": "docker", "color": "default" }] } },
            "State": { "id": "st", "name": "State", "type": "status", "status": { "options": [
                { "id": "s1", "name": "Todo", "color": "red" }, { "id": "s2", "name": "Done", "color": "green" }], "groups": [] } },
            "Kind": { "id": "kd", "name": "Kind", "type": "select", "select": { "options": [{ "id": "k1", "name": "A", "color": "purple" }] } },
            "When": { "id": "wh", "name": "When", "type": "date", "date": {} },
            "Done": { "id": "dn", "name": "Done", "type": "checkbox", "checkbox": {} },
            "Link": { "id": "ln", "name": "Link", "type": "url", "url": {} },
            "Memo": { "id": "mm", "name": "Memo", "type": "rich_text", "rich_text": {} },
            "Count": { "id": "ct", "name": "Count", "type": "number", "number": { "format": "number" } },
            "Who": { "id": "wo", "name": "Who", "type": "people", "people": {} },
            "Edited": { "id": "ed", "name": "Edited", "type": "last_edited_time", "last_edited_time": {} },
            "Sum": { "id": "sm", "name": "Sum", "type": "formula", "formula": { "expression": "1+1" } },
            "Rel": { "id": "rl", "name": "Rel", "type": "relation", "relation": {} },
        })
    }

    fn def<'a>(defs: &'a [Value], id: &str) -> &'a Value {
        defs.iter()
            .find(|d| d["id"] == id)
            .unwrap_or_else(|| panic!("no property {id}"))
    }

    #[test]
    fn schema_maps_every_supported_type_and_notes_the_rest() {
        let mut notes = Notes::default();
        let defs = properties(&schema(), &mut notes);

        assert_eq!(
            defs[0],
            json!({ "id": "title", "name": "Name", "type": "title" })
        );
        assert_eq!(defs.len(), 13);
        let types: Vec<(&str, &str)> = [
            ("tg", "multiSelect"),
            ("st", "select"),
            ("kd", "select"),
            ("wh", "date"),
            ("dn", "checkbox"),
            ("ln", "url"),
            ("mm", "text"),
            ("ct", "text"),
            ("wo", "text"),
            ("ed", "date"),
            ("sm", "text"),
            ("rl", "text"),
        ]
        .into();
        for (id, kind) in types {
            assert_eq!(def(&defs, id)["type"], kind, "{id}");
        }
        assert_eq!(
            def(&defs, "tg")["options"],
            json!([{ "id": "o1", "name": "linux", "color": "blue" }, { "id": "o2", "name": "docker", "color": "gray" }])
        );
        assert_eq!(
            notes.0,
            vec![
                "property “Rel” (relation) → text",
                "property “Sum” (formula) → text"
            ]
        );
    }

    #[test]
    fn status_becomes_a_select_with_its_options() {
        let defs = properties(&schema(), &mut Notes::default());
        assert_eq!(
            def(&defs, "st")["options"],
            json!([{ "id": "s1", "name": "Todo", "color": "red" }, { "id": "s2", "name": "Done", "color": "green" }])
        );
    }

    #[test]
    fn row_values_by_type() {
        let defs = properties(&schema(), &mut Notes::default());
        let page = json!({ "properties": {
            "Name": { "id": "title", "type": "title", "title": [text("How to "), text("tar")] },
            "Tags": { "id": "tg", "type": "multi_select", "multi_select": [{ "id": "o2", "name": "docker" }, { "id": "o1", "name": "linux" }] },
            "State": { "id": "st", "type": "status", "status": { "id": "s2", "name": "Done" } },
            "Kind": { "id": "kd", "type": "select", "select": null },
            "When": { "id": "wh", "type": "date", "date": { "start": "2026-11-30T09:00:00.000+09:00", "end": "2026-12-02", "time_zone": null } },
            "Done": { "id": "dn", "type": "checkbox", "checkbox": true },
            "Link": { "id": "ln", "type": "url", "url": "https://example.com" },
            "Memo": { "id": "mm", "type": "rich_text", "rich_text": [text("a memo")] },
            "Count": { "id": "ct", "type": "number", "number": 3.5 },
            "Who": { "id": "wo", "type": "people", "people": [{ "id": "u1", "name": "Kim" }, { "id": "u2", "name": "Lee" }] },
            "Edited": { "id": "ed", "type": "last_edited_time", "last_edited_time": "2026-11-29T23:10:00.000Z" },
            "Sum": { "id": "sm", "type": "formula", "formula": { "type": "number", "number": 2 } },
            "Rel": { "id": "rl", "type": "relation", "relation": [{ "id": "x" }] },
        } });

        let (title, values) = row(&page, &defs);

        assert_eq!(title, "How to tar");
        assert_eq!(
            Value::Object(values),
            json!({ "tg": ["o2", "o1"], "st": "s2", "wh": { "start": "2026-11-30", "end": "2026-12-02" }, "dn": true,
                "ln": "https://example.com", "mm": "a memo", "ct": "3.5", "wo": "Kim, Lee", "ed": { "start": "2026-11-29" }, "sm": "2" })
        );
    }

    #[test]
    fn created_and_edited_times_parse_to_millis() {
        assert_eq!(millis("1970-01-01T00:00:00.000Z"), Some(0));
        assert_eq!(millis("2020-03-17T19:10:04.968Z"), Some(1_584_472_204_968));
        assert_eq!(millis("2024-02-29T12:00:00Z"), Some(1_709_208_000_000));
        assert_eq!(millis("yesterday"), None);
    }

    #[test]
    fn table_list_board_views_with_filter_sort_group() {
        let defs = properties(&schema(), &mut Notes::default());
        let mut notes = Notes::default();
        let table = view(
            &json!({ "id": "v1", "name": "By tag", "type": "table",
                "filter": { "and": [
                    { "property": "Tags", "multi_select": { "contains": "linux" } },
                    { "property": "dn", "checkbox": { "equals": false } },
                    { "property": "When", "date": { "after": "2026-01-01T00:00:00Z" } },
                    { "property": "Memo", "rich_text": { "is_not_empty": true } } ] },
                "sorts": [{ "property": "When", "direction": "descending" }, { "property": "Name", "direction": "ascending" }] }),
            &defs,
            &mut notes,
        )
        .unwrap();

        assert_eq!(
            table,
            json!({ "id": "v1", "name": "By tag", "type": "table",
                "visible": ["title", "ct", "dn", "ed", "kd", "ln", "mm", "rl", "st", "sm", "tg", "wh", "wo"],
                "filters": [
                    { "propertyId": "tg", "op": "contains", "value": "o1" },
                    { "propertyId": "dn", "op": "unchecked" },
                    { "propertyId": "wh", "op": "after", "value": "2026-01-01" },
                    { "propertyId": "mm", "op": "isNotEmpty" } ],
                "sorts": [{ "propertyId": "wh", "direction": "desc" }, { "propertyId": "title", "direction": "asc" }] })
        );
        let single = view(&json!({ "id": "v2", "name": "L", "type": "list", "filter": { "property": "State", "status": { "equals": "Done" } } }), &defs, &mut notes).unwrap();
        assert_eq!(
            (single["type"].as_str(), &single["filters"]),
            (
                Some("list"),
                &json!([{ "propertyId": "st", "op": "is", "value": "s2" }])
            )
        );
        let board = view(&json!({ "id": "v3", "name": "B", "type": "board", "configuration": { "type": "board", "group_by": { "property": "State" } } }), &defs, &mut notes).unwrap();
        assert_eq!(
            (board["type"].as_str(), board["groupBy"].as_str()),
            (Some("board"), Some("st"))
        );
        assert_eq!(notes, Notes::default());
    }

    #[test]
    fn an_unsupported_view_or_filter_is_noted_not_fatal() {
        let defs = properties(&schema(), &mut Notes::default());
        let mut notes = Notes::default();

        let calendar = view(
            &json!({ "id": "v1", "name": "Cal", "type": "calendar" }),
            &defs,
            &mut notes,
        )
        .unwrap();
        assert_eq!(calendar["type"], "table");
        let or = view(&json!({ "id": "v2", "name": "Either", "type": "table", "filter": { "or": [{ "property": "Done", "checkbox": { "equals": true } }] },
            "sorts": [{ "timestamp": "created_time", "direction": "ascending" }] }), &defs, &mut notes).unwrap();
        assert_eq!((&or["filters"], &or["sorts"]), (&json!([]), &json!([])));
        let odd = view(&json!({ "id": "v3", "name": "Odd", "type": "table", "filter": { "and": [
            { "property": "Memo", "rich_text": { "starts_with": "a" } }, { "property": "Gone", "rich_text": { "contains": "a" } },
            { "property": "Kind", "select": { "equals": "No such option" } } ] } }), &defs, &mut notes).unwrap();
        assert_eq!(odd["filters"], json!([]));
        // A board whose grouping is not understood still has columns: the first select.
        let board = view(
            &json!({ "id": "v4", "name": "B", "type": "board" }),
            &defs,
            &mut notes,
        )
        .unwrap();
        assert_eq!(board["groupBy"], "kd");

        assert_eq!(
            notes.0,
            vec![
                "view “Cal”: calendar → table",
                "view “Either”: a filter was left out",
                "view “Either”: a sort was left out",
                "view “Odd”: a filter was left out",
                "view “B”: grouped by “Kind” (its grouping could not be read)"
            ]
        );
    }
}
