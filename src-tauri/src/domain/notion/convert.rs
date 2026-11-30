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
    let path = path.split(['?', '#']).next()?.replace('-', "");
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

fn language(notion: &str) -> String {
    match notion.to_lowercase().as_str() {
        "plain text" => "text".into(),
        "shell" => "bash".into(),
        "c++" => "cpp".into(),
        "c#" => "csharp".into(),
        other => other.into(),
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
            let code = json!({ "type": "codeBlock", "props": { "language": language(body["language"].as_str().unwrap_or("plain text")) },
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
            ("shell", "bash"),
            ("c++", "cpp"),
            ("c#", "csharp"),
            ("JavaScript", "javascript"),
        ] {
            assert_eq!(code(from)["props"]["language"], to, "{from}");
        }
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
}
