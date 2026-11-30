//! Notion import: reads pages and databases through the Notion API and writes them as pages.
//!
//! A page here keeps the id of the Notion page it came from. Links between pages therefore
//! need no mapping, and importing again updates the same pages instead of adding copies.
//! The network is behind `Api`; the app layer provides the real one.

pub mod commands;
pub mod convert;

use crate::domain::pages::{self, Imported, PageKind};
use crate::shared::error::{AppError, AppResult};
use convert::Notes;
use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::HashSet;
use std::path::Path;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

/// The Notion API as the import needs it. Paths are relative to `/v1/`.
pub trait Api {
    fn get(&self, path: &str) -> AppResult<Value>;
    fn post(&self, path: &str, body: &Value) -> AppResult<Value>;
    /// The bytes of a file Notion points at.
    fn download(&self, url: &str) -> AppResult<Vec<u8>>;
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RootKind {
    Page,
    Database,
}

/// Something the user can choose to import: a page or a database the integration can see
/// whose parent it cannot.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Root {
    pub id: String,
    pub kind: RootKind,
    pub title: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub icon: Option<String>,
}

pub struct Options {
    pub workspace_id: String,
    pub roots: Vec<Root>,
    /// Also replace pages that were changed in Damda since they were imported.
    pub overwrite_edited: bool,
}

/// One line of the result: which page, and what happened to it. For a skipped page `text` is
/// a code the frontend words (`changedHere`, `elsewhere`, `trashed`); for a note it is a
/// technical detail.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Item {
    pub page: String,
    pub text: String,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Report {
    /// Pages written.
    pub pages: u32,
    /// Pages left as they are (changed here, or living in another workspace).
    pub skipped: Vec<Item>,
    /// What was approximated or could not be moved.
    pub notes: Vec<Item>,
    pub cancelled: bool,
    /// Set when the import gave up (the same kind of failure three times in a row).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

fn id_of(value: &Value) -> Option<&str> {
    value.as_str().filter(|id| pages::model::is_valid_id(id))
}

fn title_of(page: &Value) -> String {
    let props = page["properties"].as_object();
    let title = props
        .into_iter()
        .flat_map(|p| p.values())
        .find(|p| p["type"] == "title");
    title
        .map(|p| convert::plain(&p["title"]))
        .unwrap_or_default()
}

fn emoji(object: &Value) -> Option<String> {
    object["icon"]["emoji"].as_str().map(str::to_owned)
}

/// Every result of a paginated listing.
fn all(mut fetch: impl FnMut(Option<&str>) -> AppResult<Value>) -> AppResult<Vec<Value>> {
    let mut out = Vec::new();
    let mut cursor: Option<String> = None;
    loop {
        let mut page = fetch(cursor.as_deref())?;
        if let Some(results) = page["results"].as_array_mut() {
            out.append(results);
        }
        match page["next_cursor"]
            .as_str()
            .filter(|_| page["has_more"] == true)
        {
            Some(next) => cursor = Some(next.to_owned()),
            None => return Ok(out),
        }
    }
}

fn listed(api: &dyn Api, path: &str) -> AppResult<Vec<Value>> {
    let sep = if path.contains('?') { '&' } else { '?' };
    all(|cursor| match cursor {
        Some(cursor) => api.get(&format!("{path}{sep}page_size=100&start_cursor={cursor}")),
        None => api.get(&format!("{path}{sep}page_size=100")),
    })
}

fn posted(api: &dyn Api, path: &str) -> AppResult<Vec<Value>> {
    all(|cursor| {
        let mut body = json!({ "page_size": 100 });
        if let Some(cursor) = cursor {
            body["start_cursor"] = json!(cursor);
        }
        api.post(path, &body)
    })
}

/// What the integration can reach whose parent it cannot: the places an import can start.
pub fn roots(api: &dyn Api) -> AppResult<Vec<Root>> {
    let found = posted(api, "search")?;
    // A database shows up as its data source; the database itself is what gets imported.
    let entry = |object: &Value| -> Option<(Root, Value)> {
        if object["in_trash"] == true {
            return None;
        }
        match object["object"].as_str()? {
            "page" => {
                let root = Root {
                    id: id_of(&object["id"])?.into(),
                    kind: RootKind::Page,
                    title: title_of(object),
                    icon: emoji(object),
                };
                Some((root, object["parent"].clone()))
            }
            "data_source" => {
                let id = id_of(&object["parent"]["database_id"])?;
                let root = Root {
                    id: id.into(),
                    kind: RootKind::Database,
                    title: convert::plain(&object["title"]),
                    icon: emoji(object),
                };
                Some((root, object["database_parent"].clone()))
            }
            _ => None,
        }
    };
    let entries: Vec<(Root, Value)> = found.iter().filter_map(entry).collect();
    let mut known: HashSet<String> = entries.iter().map(|(root, _)| root.id.clone()).collect();
    known.extend(
        found
            .iter()
            .filter_map(|o| o["id"].as_str().map(str::to_owned)),
    );
    let mut out: Vec<Root> = Vec::new();
    for (root, parent) in entries {
        let inside = ["page_id", "database_id", "data_source_id"]
            .iter()
            .any(|k| parent[*k].as_str().is_some_and(|id| known.contains(id)));
        if !inside && !out.iter().any(|r| r.id == root.id) {
            out.push(root);
        }
    }
    Ok(out)
}

enum Child {
    Page(String),
    Database(String),
}

enum State {
    New,
    /// As the last import left it; `edited_at` is the Notion edit time it was imported at.
    Unchanged {
        edited_at: Value,
    },
    Edited,
    Elsewhere,
    Trashed,
}

/// How far an import has got: `done` of the `found` pages and databases. `found` grows while
/// the import runs (a page shows its subpages only once it is read), so it is a lower bound of
/// the total until `done` reaches it at the end.
#[derive(Debug, Clone, Serialize)]
pub struct Progress<'a> {
    pub done: u32,
    pub found: u32,
    /// Title of the page or database just handled.
    pub current: &'a str,
}

struct Walk<'a> {
    api: &'a dyn Api,
    db: &'a Mutex<Connection>,
    notes: &'a Path,
    options: &'a Options,
    cancel: &'a AtomicBool,
    progress: &'a dyn Fn(&Progress),
    done: u32,
    found: u32,
    current: String,
    report: Report,
    failures: u32,
    seen: HashSet<String>,
}

/// Imports the chosen pages and databases with everything under them. Never fails as a whole:
/// what went wrong is in the report, and every page file written is complete.
pub fn run(
    api: &dyn Api,
    db: &Mutex<Connection>,
    notes: &Path,
    options: &Options,
    cancel: &AtomicBool,
    progress: &dyn Fn(&Progress),
) -> Report {
    let mut walk = Walk {
        api,
        db,
        notes,
        options,
        cancel,
        progress,
        done: 0,
        found: options.roots.len() as u32,
        current: String::new(),
        report: Report::default(),
        failures: 0,
        seen: HashSet::new(),
    };
    for root in &options.roots {
        match root.kind {
            RootKind::Page => walk.page(&root.id, None, None, None),
            RootKind::Database => walk.database(&root.id, None),
        }
    }
    walk.report.cancelled = cancel.load(Ordering::Relaxed);
    walk.report
}

impl Walk<'_> {
    /// One more page or database handled, whatever came of it.
    fn advance(&mut self) {
        self.done += 1;
        (self.progress)(&Progress {
            done: self.done,
            found: self.found,
            current: &self.current,
        });
    }

    fn stopped(&self) -> bool {
        self.cancel.load(Ordering::Relaxed) || self.report.error.is_some()
    }

    fn note(&mut self, page: &str, text: impl Into<String>) {
        self.report.notes.push(Item {
            page: page.to_owned(),
            text: text.into(),
        });
    }

    /// Records the outcome of one page or database. Three failures of Notion or the network in
    /// a row end the import: by then it is the token or the connection, not the pages. A page
    /// refused here (its parent kept elsewhere, say) does not count.
    fn settle(&mut self, label: &str, result: AppResult<()>) {
        match result {
            Ok(()) => self.failures = 0,
            Err(e) => {
                self.note(label, format!("not imported: {e}"));
                if !matches!(e, AppError::Remote(_)) {
                    return;
                }
                self.failures += 1;
                if self.failures >= 3 {
                    self.report.error = Some(e.to_string());
                }
            }
        }
    }

    /// Whether the page is in the target workspace now (written, or already there).
    fn present(&self, id: &str) -> bool {
        let conn = self.db.lock().unwrap();
        pages::get_meta(&conn, id).is_ok_and(|meta| meta.workspace_id == self.options.workspace_id)
    }

    fn state(&self, id: &str) -> AppResult<State> {
        let conn = self.db.lock().unwrap();
        let meta = match pages::get_meta(&conn, id) {
            Ok(meta) => meta,
            Err(AppError::NotFound(_)) => return Ok(State::New),
            Err(e) => return Err(e),
        };
        if meta.workspace_id != self.options.workspace_id {
            return Ok(State::Elsewhere);
        }
        if meta.trashed_at.is_some() {
            return Ok(State::Trashed);
        }
        let page = pages::get(&conn, self.notes, id)?;
        let untouched = page
            .extra
            .get("notion")
            .is_some_and(|n| n["importedAt"] == page.updated_at);
        Ok(if untouched {
            State::Unchanged {
                edited_at: page.extra["notion"]["editedAt"].clone(),
            }
        } else {
            State::Edited
        })
    }

    /// Whether to write this page, noting why not.
    /// Whether to write this page, noting why not. A page that has not changed in Notion
    /// since it was imported is not written again (nor are its files fetched again).
    fn writable(&mut self, id: &str, title: &str, edited_at: &Value) -> AppResult<bool> {
        let skip = |report: &mut Report, why: &str| {
            report.skipped.push(Item {
                page: title.to_owned(),
                text: why.into(),
            });
            Ok(false)
        };
        match self.state(id)? {
            State::New => Ok(true),
            State::Unchanged { edited_at: was } => Ok(was != *edited_at),
            State::Trashed => skip(&mut self.report, "trashed"),
            State::Edited if self.options.overwrite_edited => Ok(true),
            State::Edited => {
                self.report.skipped.push(Item {
                    page: title.to_owned(),
                    text: "changedHere".into(),
                });
                Ok(false)
            }
            State::Elsewhere => {
                self.report.skipped.push(Item {
                    page: title.to_owned(),
                    text: "elsewhere".into(),
                });
                Ok(false)
            }
        }
    }

    /// The converted children of a block or page. Subpages and databases found on the way are
    /// collected in `found`, not descended into: they are pages of their own.
    fn blocks(
        &self,
        parent: &str,
        notes: &mut Notes,
        found: &mut Vec<Child>,
    ) -> AppResult<Vec<Value>> {
        let mut out = Vec::new();
        for block in listed(self.api, &format!("blocks/{parent}/children"))? {
            let id = block["id"].as_str().unwrap_or_default();
            let children = match block["type"].as_str().unwrap_or_default() {
                "child_page" => {
                    found.push(Child::Page(id.to_owned()));
                    Vec::new()
                }
                "child_database" => {
                    found.push(Child::Database(id.to_owned()));
                    Vec::new()
                }
                // What cannot be read (a synced block from a page this integration cannot
                // see, say) is lost with a note; the rest of the page is still imported.
                kind if block["has_children"] == true => match self.blocks(id, notes, found) {
                    Ok(children) => children,
                    Err(e) => {
                        notes.add(format!("the contents of a {kind} could not be read: {e}"));
                        Vec::new()
                    }
                },
                _ => Vec::new(),
            };
            out.extend(convert::block(&block, children, notes));
        }
        Ok(out)
    }

    /// Downloads the file at `url` and stores it for the page. Returns the stored name.
    fn fetch(&self, page_id: &str, name: &str, url: &str) -> AppResult<String> {
        let bytes = self.api.download(url)?;
        pages::import_attachment(
            self.notes,
            &self.options.workspace_id,
            page_id,
            name,
            &bytes,
        )
    }

    /// Replaces the Notion-hosted files in `blocks` with attachments of the page. A file that
    /// cannot be stored leaves its name as text, never a reference to nothing.
    /// The names of the stored files are added to `stored`.
    fn store_files(
        &self,
        page_id: &str,
        blocks: &mut [Value],
        notes: &mut Notes,
        stored: &mut Vec<String>,
    ) {
        for block in blocks {
            if let Some(children) = block["children"].as_array_mut() {
                self.store_files(page_id, children, notes, stored);
            }
            if block["props"][convert::DOWNLOAD] != true {
                continue;
            }
            let name = block["props"]["name"].as_str().unwrap_or("file").to_owned();
            let url = block["props"]["url"]
                .as_str()
                .unwrap_or_default()
                .to_owned();
            match self.fetch(page_id, &name, &url) {
                Ok(file) => {
                    let props = block["props"].as_object_mut().expect("checked above");
                    props.remove(convert::DOWNLOAD);
                    props.insert(
                        "url".into(),
                        json!(format!("attachment://{page_id}/{file}")),
                    );
                    stored.push(file);
                }
                Err(e) => {
                    notes.add(format!("file “{name}” could not be stored: {e}"));
                    *block = json!({ "type": "paragraph", "content": [{ "type": "text", "text": name, "styles": {} }], "children": [] });
                }
            }
        }
    }

    fn times(object: &Value) -> (i64, i64) {
        let at = |key: &str| object[key].as_str().and_then(convert::millis).unwrap_or(0);
        (at("created_time"), at("last_edited_time"))
    }

    fn stamp(object: &Value, updated_at: i64) -> serde_json::Map<String, Value> {
        let notion = json!({ "id": object["id"], "editedAt": object["last_edited_time"], "importedAt": updated_at });
        serde_json::Map::from_iter([("notion".to_owned(), notion)])
    }

    /// One page with its content, then the pages and databases inside it. `row` gives the
    /// property definitions when the page is a row of a database; `known` is the page object
    /// when a query already returned it.
    fn page(
        &mut self,
        id: &str,
        parent: Option<&str>,
        row: Option<&[Value]>,
        known: Option<&Value>,
    ) {
        if self.stopped() || !self.seen.insert(id.to_owned()) {
            return;
        }
        self.current = id.to_owned();
        let mut found = Vec::new();
        let result = self.page_inner(id, parent, row, known, &mut found);
        self.settle(id, result);
        // Under a page that is not here (kept elsewhere, or not written), nothing can go.
        let present = self.present(id);
        if present {
            self.found += found.len() as u32;
        }
        self.advance();
        if !present {
            return;
        }
        for child in found {
            match child {
                Child::Page(child) => self.page(&child, Some(id), None, None),
                Child::Database(child) => self.database(&child, Some(id)),
            }
        }
    }

    fn page_inner(
        &mut self,
        id: &str,
        parent: Option<&str>,
        row: Option<&[Value]>,
        known: Option<&Value>,
        found: &mut Vec<Child>,
    ) -> AppResult<()> {
        if id_of(&json!(id)).is_none() {
            return Err(AppError::InvalidInput(format!("not a page id: {id}")));
        }
        let fetched;
        let object = match known {
            Some(object) => object,
            None => {
                fetched = self.api.get(&format!("pages/{id}"))?;
                &fetched
            }
        };
        let (title, properties) = match row {
            Some(defs) => convert::row(object, defs),
            None => (title_of(object), serde_json::Map::new()),
        };
        self.current = title.clone();
        let mut notes = Notes::default();
        // Read even when the page itself is kept as it is: its subpages may be new.
        let mut content = self.blocks(id, &mut notes, found)?;
        if self.writable(id, &title, &object["last_edited_time"])? {
            let mut stored = Vec::new();
            self.store_files(id, &mut content, &mut notes, &mut stored);
            let cover = &object["cover"];
            let cover = match cover["file"]["url"]
                .as_str()
                .or(cover["external"]["url"].as_str())
            {
                Some(url) => match self.fetch(id, "cover.jpg", url) {
                    Ok(file) => {
                        stored.push(file.clone());
                        Some(file)
                    }
                    Err(e) => {
                        notes.add(format!("the cover could not be stored: {e}"));
                        None
                    }
                },
                None => None,
            };
            let (created_at, updated_at) = Self::times(object);
            let page = Imported {
                id: id.to_owned(),
                parent_id: parent.map(str::to_owned),
                title: title.clone(),
                icon: emoji(object),
                kind: PageKind::Page,
                created_at,
                updated_at,
                cover,
                database: None,
                properties,
                content: Value::Array(content),
                extra: Self::stamp(object, updated_at),
            };
            pages::import(
                &self.db.lock().unwrap(),
                self.notes,
                &self.options.workspace_id,
                page,
            )?;
            // The files of the version this one replaced. Only an import writes them, and
            // only an unchanged page (or one the user agreed to overwrite) gets here.
            if let Err(e) = pages::import_retain_attachments(
                self.notes,
                &self.options.workspace_id,
                id,
                &stored,
            ) {
                notes.add(format!("old files could not be removed: {e}"));
            }
            self.report.pages += 1;
        }
        for note in notes.0 {
            self.note(&title, note);
        }
        Ok(())
    }

    /// A database: its definition as a page, then every row.
    fn database(&mut self, id: &str, parent: Option<&str>) {
        if self.stopped() || !self.seen.insert(id.to_owned()) {
            return;
        }
        self.current = id.to_owned();
        let mut rows = Vec::new();
        let mut defs = Vec::new();
        let result = self.database_inner(id, parent, &mut defs, &mut rows);
        self.settle(id, result);
        let present = self.present(id);
        if present {
            self.found += rows.len() as u32;
        }
        self.advance();
        if !present {
            return;
        }
        for row in rows {
            if let Some(row_id) = row["id"].as_str() {
                self.page(row_id, Some(id), Some(&defs), Some(&row));
            }
        }
    }

    fn database_inner(
        &mut self,
        id: &str,
        parent: Option<&str>,
        defs: &mut Vec<Value>,
        rows: &mut Vec<Value>,
    ) -> AppResult<()> {
        if id_of(&json!(id)).is_none() {
            return Err(AppError::InvalidInput(format!("not a database id: {id}")));
        }
        let object = self.api.get(&format!("databases/{id}"))?;
        let title = convert::plain(&object["title"]);
        self.current = title.clone();
        let sources = object["data_sources"]
            .as_array()
            .cloned()
            .unwrap_or_default();
        let Some(source) = sources.first().and_then(|s| s["id"].as_str()) else {
            return Err(AppError::InvalidInput(
                "the database has no data source".into(),
            ));
        };
        let mut notes = Notes::default();
        if sources.len() > 1 {
            notes.add(format!(
                "only the first of its {} data sources was imported",
                sources.len()
            ));
        }
        let schema = self.api.get(&format!("data_sources/{source}"))?;
        *defs = convert::properties(&schema["properties"], &mut notes);
        // Views are a bonus: when they cannot be read, the database still gets a table.
        let mut views = Vec::new();
        match listed(self.api, &format!("views?database_id={id}")) {
            Ok(refs) => {
                for view in refs.iter().filter_map(|r| r["id"].as_str()) {
                    match self.api.get(&format!("views/{view}")) {
                        Ok(view) => views.extend(convert::view(&view, defs, &mut notes)),
                        Err(e) => notes.add(format!("a view could not be read: {e}")),
                    }
                }
            }
            Err(e) => notes.add(format!("the views could not be read: {e}")),
        }
        if views.is_empty() {
            let visible: Vec<Value> = defs.iter().map(|d| d["id"].clone()).collect();
            views.push(json!({ "id": "table", "name": "Table", "type": "table", "visible": visible, "filters": [], "sorts": [] }));
        }
        *rows = posted(self.api, &format!("data_sources/{source}/query"))?;
        if self.writable(id, &title, &object["last_edited_time"])? {
            let (created_at, updated_at) = Self::times(&object);
            let page = Imported {
                id: id.to_owned(),
                parent_id: parent.map(str::to_owned),
                title: title.clone(),
                icon: emoji(&object),
                kind: PageKind::Database,
                created_at,
                updated_at,
                cover: None,
                database: Some(json!({ "properties": defs, "views": views })),
                properties: serde_json::Map::new(),
                content: json!([]),
                extra: Self::stamp(&object, updated_at),
            };
            pages::import(
                &self.db.lock().unwrap(),
                self.notes,
                &self.options.workspace_id,
                page,
            )?;
            self.report.pages += 1;
        }
        for note in notes.0 {
            self.note(&title, note);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::workspaces;
    use crate::shared::db;
    use std::cell::RefCell;
    use std::collections::HashMap;

    const ROOT: &str = "aaaaaaaa-0000-4000-8000-000000000001";
    const SUB: &str = "aaaaaaaa-0000-4000-8000-000000000002";
    const DB: &str = "bbbbbbbb-0000-4000-8000-000000000001";
    const SRC: &str = "bbbbbbbb-0000-4000-8000-000000000002";
    const ROW1: &str = "cccccccc-0000-4000-8000-000000000001";
    const ROW2: &str = "cccccccc-0000-4000-8000-000000000002";

    /// Canned answers by path. A path without an answer is an API error.
    #[derive(Default)]
    struct FakeApi {
        answers: HashMap<String, Value>,
        files: HashMap<String, Vec<u8>>,
        calls: RefCell<Vec<String>>,
    }

    impl FakeApi {
        fn on(&mut self, path: &str, answer: Value) {
            self.answers.insert(path.to_owned(), answer);
        }

        fn answer(&self, path: &str) -> AppResult<Value> {
            self.calls.borrow_mut().push(path.to_owned());
            let path = path
                .split("page_size")
                .next()
                .unwrap()
                .trim_end_matches(['?', '&']);
            self.answers
                .get(path)
                .cloned()
                .ok_or_else(|| AppError::Remote(format!("404 {path}")))
        }
    }

    impl Api for FakeApi {
        fn get(&self, path: &str) -> AppResult<Value> {
            self.answer(path)
        }

        fn post(&self, path: &str, body: &Value) -> AppResult<Value> {
            // A follow-up request is answered from "<path>#<cursor>".
            match body["start_cursor"].as_str() {
                Some(cursor) => self.answer(&format!("{path}#{cursor}")),
                None => self.answer(path),
            }
        }

        fn download(&self, url: &str) -> AppResult<Vec<u8>> {
            self.files
                .get(url)
                .cloned()
                .ok_or_else(|| AppError::Remote("download failed".into()))
        }
    }

    fn rich(s: &str) -> Value {
        json!([{ "type": "text", "plain_text": s, "href": null, "text": { "content": s, "link": null }, "annotations": {} }])
    }

    fn list(results: Value) -> Value {
        json!({ "object": "list", "results": results, "has_more": false, "next_cursor": null })
    }

    fn npage(id: &str, title: &str) -> Value {
        json!({ "object": "page", "id": id, "created_time": "2026-01-01T00:00:00.000Z", "last_edited_time": "2026-01-02T00:00:00.000Z",
            "icon": { "type": "emoji", "emoji": "📄" }, "cover": null, "parent": { "type": "workspace", "workspace": true },
            "properties": { "title": { "id": "title", "type": "title", "title": rich(title) } } })
    }

    fn para(id: &str, s: &str) -> Value {
        json!({ "object": "block", "id": id, "type": "paragraph", "has_children": false, "paragraph": { "rich_text": rich(s) } })
    }

    /// A page with a paragraph, a hosted image and a subpage; the subpage has one paragraph.
    fn tree() -> FakeApi {
        let mut api = FakeApi::default();
        api.on(&format!("pages/{ROOT}"), npage(ROOT, "Root"));
        api.on(
            &format!("blocks/{ROOT}/children"),
            list(json!([
                para("b1", "hello"),
                { "object": "block", "id": "b2", "type": "image", "has_children": false,
                  "image": { "type": "file", "file": { "url": "https://files.notion/shot.png?sig=1" }, "caption": [] } },
                { "object": "block", "id": SUB, "type": "child_page", "has_children": true, "child_page": { "title": "Sub" } },
            ])),
        );
        api.on(&format!("pages/{SUB}"), npage(SUB, "Sub"));
        api.on(
            &format!("blocks/{SUB}/children"),
            list(json!([para("b3", "inside")])),
        );
        api.files
            .insert("https://files.notion/shot.png?sig=1".into(), vec![1, 2, 3]);
        api
    }

    /// A database with two rows; the first row has content.
    fn database(api: &mut FakeApi) {
        api.on(&format!("databases/{DB}"), json!({ "object": "database", "id": DB, "title": rich("Tips"), "icon": null,
            "created_time": "2026-01-01T00:00:00.000Z", "last_edited_time": "2026-01-03T00:00:00.000Z", "data_sources": [{ "id": SRC, "name": "Tips" }] }));
        api.on(&format!("data_sources/{SRC}"), json!({ "object": "data_source", "id": SRC, "properties": {
            "Name": { "id": "title", "name": "Name", "type": "title", "title": {} },
            "Tags": { "id": "tg", "name": "Tags", "type": "multi_select", "multi_select": { "options": [{ "id": "o1", "name": "linux", "color": "blue" }] } } } }));
        api.on(
            &format!("views?database_id={DB}"),
            list(json!([{ "object": "view", "id": "v1" }])),
        );
        api.on(
            "views/v1",
            json!({ "object": "view", "id": "v1", "name": "By tag", "type": "list",
            "filter": { "property": "Tags", "multi_select": { "contains": "linux" } } }),
        );
        let row = |id: &str, title: &str, tags: Value| {
            let mut page = npage(id, title);
            page["properties"] = json!({ "Name": { "id": "title", "type": "title", "title": rich(title) },
                "Tags": { "id": "tg", "type": "multi_select", "multi_select": tags } });
            page
        };
        api.on(
            &format!("data_sources/{SRC}/query"),
            list(json!([
                row(ROW1, "tar", json!([{ "id": "o1", "name": "linux" }])),
                row(ROW2, "empty", json!([]))
            ])),
        );
        api.on(
            &format!("blocks/{ROW1}/children"),
            list(json!([para("b9", "tar -xzf")])),
        );
        api.on(&format!("blocks/{ROW2}/children"), list(json!([])));
    }

    struct Home {
        dir: tempfile::TempDir,
        db: Mutex<Connection>,
        ws: String,
    }

    fn home() -> Home {
        let dir = tempfile::tempdir().unwrap();
        let conn = db::open_in_memory().unwrap();
        workspaces::store::init(dir.path(), "Notes").unwrap();
        workspaces::reindex_all(&conn, dir.path()).unwrap();
        let ws = workspaces::list(&conn).unwrap()[0].id.clone();
        Home {
            dir,
            db: Mutex::new(conn),
            ws,
        }
    }

    impl Home {
        fn import(&self, api: &FakeApi, roots: &[(&str, RootKind)], overwrite: bool) -> Report {
            let roots = roots
                .iter()
                .map(|(id, kind)| Root {
                    id: (*id).into(),
                    kind: *kind,
                    title: String::new(),
                    icon: None,
                })
                .collect();
            let options = Options {
                workspace_id: self.ws.clone(),
                roots,
                overwrite_edited: overwrite,
            };
            run(
                api,
                &self.db,
                self.dir.path(),
                &options,
                &AtomicBool::new(false),
                &|_| {},
            )
        }

        fn page(&self, id: &str) -> pages::Page {
            pages::get(&self.db.lock().unwrap(), self.dir.path(), id).unwrap()
        }

        fn ids(&self) -> Vec<String> {
            let mut ids: Vec<String> = pages::list(&self.db.lock().unwrap(), &self.ws)
                .unwrap()
                .into_iter()
                .map(|p| p.id)
                .collect();
            ids.sort();
            ids
        }
    }

    #[test]
    fn imports_a_page_tree_with_subpages_and_content() {
        let home = home();
        let report = home.import(&tree(), &[(ROOT, RootKind::Page)], false);

        assert_eq!(
            report,
            Report {
                pages: 2,
                ..Report::default()
            }
        );
        let root = home.page(ROOT);
        assert_eq!(
            (
                root.title.as_str(),
                root.icon.as_deref(),
                root.parent_id.as_deref()
            ),
            ("Root", Some("📄"), None)
        );
        assert_eq!(
            (root.created_at, root.updated_at),
            (1_767_225_600_000, 1_767_312_000_000)
        );
        assert_eq!(root.content[0]["content"][0]["text"], "hello");
        // The hosted image is now a file of the page.
        let url = root.content[1]["props"]["url"].as_str().unwrap();
        let file = url
            .strip_prefix(&format!("attachment://{ROOT}/"))
            .expect("an attachment reference");
        assert!(file.ends_with(".png"));
        let stored = workspaces::store::dir_of(home.dir.path(), &home.ws)
            .unwrap()
            .join("attachments")
            .join(ROOT)
            .join(file);
        assert_eq!(std::fs::read(stored).unwrap(), vec![1, 2, 3]);
        assert!(root.content[1]["props"].get(convert::DOWNLOAD).is_none());
        assert_eq!(
            root.content[2],
            json!({ "type": "subPage", "props": { "pageId": SUB }, "children": [] })
        );
        let sub = home.page(SUB);
        assert_eq!(
            (
                sub.parent_id.as_deref(),
                sub.content[0]["content"][0]["text"].as_str()
            ),
            (Some(ROOT), Some("inside"))
        );
    }

    #[test]
    fn imports_a_database_with_rows_views_and_row_content() {
        let home = home();
        let mut api = FakeApi::default();
        database(&mut api);

        let report = home.import(&api, &[(DB, RootKind::Database)], false);

        assert_eq!(
            report,
            Report {
                pages: 3,
                ..Report::default()
            }
        );
        let db = home.page(DB);
        assert_eq!((db.kind.as_str(), db.title.as_str()), ("database", "Tips"));
        let def = db.database.unwrap();
        assert_eq!(
            def["properties"][0],
            json!({ "id": "title", "name": "Name", "type": "title" })
        );
        assert_eq!(
            def["views"],
            json!([{ "id": "v1", "name": "By tag", "type": "list", "visible": ["title", "tg"],
            "filters": [{ "propertyId": "tg", "op": "contains", "value": "o1" }], "sorts": [] }])
        );
        let row = home.page(ROW1);
        assert_eq!(
            (row.parent_id.as_deref(), row.title.as_str()),
            (Some(DB), "tar")
        );
        assert_eq!(Value::Object(row.properties), json!({ "tg": ["o1"] }));
        assert_eq!(row.content[0]["content"][0]["text"], "tar -xzf");
        assert!(home.page(ROW2).properties.is_empty());
    }

    #[test]
    fn an_inline_database_becomes_a_block_and_a_child_database() {
        let home = home();
        let mut api = FakeApi::default();
        database(&mut api);
        api.on(&format!("pages/{ROOT}"), npage(ROOT, "Root"));
        api.on(&format!("blocks/{ROOT}/children"), list(json!([
            { "object": "block", "id": DB, "type": "child_database", "has_children": false, "child_database": { "title": "Tips" } }])));
        // Views that cannot be read are not a reason to lose the database.
        api.answers.remove(&format!("views?database_id={DB}"));

        let report = home.import(&api, &[(ROOT, RootKind::Page)], false);

        assert_eq!(report.pages, 4);
        assert_eq!(
            home.page(ROOT).content,
            json!([{ "type": "database", "props": { "pageId": DB }, "children": [] }])
        );
        let db = home.page(DB);
        assert_eq!(db.parent_id.as_deref(), Some(ROOT));
        assert_eq!(db.database.unwrap()["views"][0]["type"], "table");
        assert_eq!(report.notes.len(), 1);
        assert!(
            report.notes[0]
                .text
                .starts_with("the views could not be read"),
            "{:?}",
            report.notes
        );
    }

    #[test]
    fn a_second_import_updates_in_place() {
        let home = home();
        let mut api = tree();
        home.import(&api, &[(ROOT, RootKind::Page)], false);
        let before = home.ids();

        api.on(
            &format!("blocks/{SUB}/children"),
            list(json!([para("b3", "inside, edited in Notion")])),
        );
        let mut sub = npage(SUB, "Sub");
        sub["last_edited_time"] = json!("2026-02-01T00:00:00.000Z");
        api.on(&format!("pages/{SUB}"), sub);
        let report = home.import(&api, &[(ROOT, RootKind::Page)], false);

        // Only the page that changed in Notion is written again.
        assert_eq!((report.pages, report.skipped.len()), (1, 0));
        assert_eq!(home.ids(), before);
        assert_eq!(
            home.page(SUB).content[0]["content"][0]["text"],
            "inside, edited in Notion"
        );
    }

    #[test]
    fn a_page_edited_here_is_skipped_unless_overwrite() {
        let home = home();
        let api = tree();
        home.import(&api, &[(ROOT, RootKind::Page)], false);
        pages::rename(
            &home.db.lock().unwrap(),
            home.dir.path(),
            SUB,
            "Renamed here",
        )
        .unwrap();

        let report = home.import(&api, &[(ROOT, RootKind::Page)], false);

        assert_eq!(report.pages, 0);
        assert_eq!(
            report.skipped,
            vec![Item {
                page: "Sub".into(),
                text: "changedHere".into()
            }]
        );
        assert_eq!(home.page(SUB).title, "Renamed here");

        let report = home.import(&api, &[(ROOT, RootKind::Page)], true);
        assert_eq!((report.pages, report.skipped.len()), (1, 0));
        assert_eq!(home.page(SUB).title, "Sub");
    }

    #[test]
    fn cancel_stops_between_pages_and_leaves_whole_files() {
        let home = home();
        let api = tree();
        let cancel = AtomicBool::new(false);
        let roots = vec![Root {
            id: ROOT.into(),
            kind: RootKind::Page,
            title: String::new(),
            icon: None,
        }];
        let options = Options {
            workspace_id: home.ws.clone(),
            roots,
            overwrite_edited: false,
        };

        // Cancelled as soon as the first page is written.
        let report = run(&api, &home.db, home.dir.path(), &options, &cancel, &|_| {
            cancel.store(true, Ordering::Relaxed)
        });

        assert_eq!((report.pages, report.cancelled), (1, true));
        assert_eq!(home.ids(), vec![ROOT]);
        assert_eq!(home.page(ROOT).content.as_array().unwrap().len(), 3);
        // Running it again finishes the job.
        let again = home.import(&api, &[(ROOT, RootKind::Page)], false);
        assert_eq!((again.pages, again.cancelled), (1, false));
        assert_eq!(home.ids(), vec![ROOT, SUB]);
    }

    #[test]
    fn a_failed_download_is_reported_and_leaves_no_reference() {
        let home = home();
        let mut api = tree();
        api.files.clear();

        let report = home.import(&api, &[(ROOT, RootKind::Page)], false);

        assert_eq!(report.pages, 2);
        assert_eq!(
            report.notes,
            vec![Item {
                page: "Root".into(),
                text: "file “shot.png” could not be stored: download failed".into()
            }]
        );
        let root = home.page(ROOT);
        assert_eq!(
            root.content[1],
            json!({ "type": "paragraph", "content": [{ "type": "text", "text": "shot.png", "styles": {} }], "children": [] })
        );
        assert!(
            !serde_json::to_string(&root.content)
                .unwrap()
                .contains("files.notion")
        );
    }

    #[test]
    fn one_failing_page_does_not_stop_the_rest_but_three_in_a_row_do() {
        let home = home();
        let mut api = tree();
        api.answers.remove(&format!("blocks/{SUB}/children"));

        let report = home.import(&api, &[(ROOT, RootKind::Page)], false);
        assert_eq!((report.pages, report.error.as_deref()), (1, None));
        assert_eq!(report.notes.len(), 1);
        assert!(report.notes[0].text.starts_with("not imported"));

        let gone = [
            ("dddddddd-0000-4000-8000-000000000001", RootKind::Page),
            ("dddddddd-0000-4000-8000-000000000002", RootKind::Page),
            ("dddddddd-0000-4000-8000-000000000003", RootKind::Page),
            (ROOT, RootKind::Page),
        ];
        let report = home.import(&FakeApi::default(), &gone, false);
        assert_eq!(report.pages, 0);
        assert!(report.error.is_some());
        assert_eq!(report.notes.len(), 3);
    }

    #[test]
    fn roots_are_the_results_without_a_parent_in_the_results() {
        let mut api = FakeApi::default();
        let mut child = npage(SUB, "Sub");
        child["parent"] = json!({ "type": "page_id", "page_id": ROOT });
        let mut row = npage(ROW1, "Row");
        row["parent"] =
            json!({ "type": "data_source_id", "data_source_id": SRC, "database_id": DB });
        let mut shared = npage(ROW2, "Shared alone");
        shared["parent"] =
            json!({ "type": "page_id", "page_id": "eeeeeeee-0000-4000-8000-000000000001" });
        let mut trashed = npage("ffffffff-0000-4000-8000-000000000001", "Old");
        trashed["in_trash"] = json!(true);
        let source = json!({ "object": "data_source", "id": SRC, "title": rich("Tips"), "icon": { "type": "emoji", "emoji": "💡" },
            "parent": { "type": "database_id", "database_id": DB }, "database_parent": { "type": "workspace", "workspace": true } });
        api.on(
            "search",
            list(json!([
                npage(ROOT, "Root"),
                child,
                source,
                row,
                shared,
                trashed
            ])),
        );

        assert_eq!(
            roots(&api).unwrap(),
            vec![
                Root {
                    id: ROOT.into(),
                    kind: RootKind::Page,
                    title: "Root".into(),
                    icon: Some("📄".into())
                },
                Root {
                    id: DB.into(),
                    kind: RootKind::Database,
                    title: "Tips".into(),
                    icon: Some("💡".into())
                },
                Root {
                    id: ROW2.into(),
                    kind: RootKind::Page,
                    title: "Shared alone".into(),
                    icon: Some("📄".into())
                },
            ]
        );
    }

    #[test]
    fn listings_follow_the_cursor() {
        let mut api = FakeApi::default();
        api.on(
            "search",
            json!({ "results": [npage(ROOT, "One")], "has_more": true, "next_cursor": "c2" }),
        );
        api.on("search#c2", list(json!([npage(SUB, "Two")])));

        let titles: Vec<String> = roots(&api).unwrap().into_iter().map(|r| r.title).collect();

        assert_eq!(titles, vec!["One", "Two"]);
    }

    fn attachment_files(home: &Home, page: &str) -> usize {
        let dir = workspaces::store::dir_of(home.dir.path(), &home.ws)
            .unwrap()
            .join("attachments")
            .join(page);
        std::fs::read_dir(dir).map(|d| d.count()).unwrap_or(0)
    }

    #[test]
    fn an_unchanged_page_is_not_rewritten_and_a_changed_one_leaves_no_old_files() {
        let home = home();
        let mut api = tree();
        home.import(&api, &[(ROOT, RootKind::Page)], false);
        assert_eq!(attachment_files(&home, ROOT), 1);

        let again = home.import(&api, &[(ROOT, RootKind::Page)], false);
        assert_eq!(again.pages, 0);
        assert_eq!(attachment_files(&home, ROOT), 1);

        let mut root = npage(ROOT, "Root");
        root["last_edited_time"] = json!("2026-02-01T00:00:00.000Z");
        api.on(&format!("pages/{ROOT}"), root);
        let changed = home.import(&api, &[(ROOT, RootKind::Page)], false);
        assert_eq!(changed.pages, 1);
        // The image was stored again for the new version; the old copy is gone.
        assert_eq!(attachment_files(&home, ROOT), 1);
        let url = home.page(ROOT).content[1]["props"]["url"]
            .as_str()
            .unwrap()
            .to_owned();
        let file = url.rsplit('/').next().unwrap().to_owned();
        let dir = workspaces::store::dir_of(home.dir.path(), &home.ws)
            .unwrap()
            .join("attachments")
            .join(ROOT);
        assert!(dir.join(file).exists());
    }

    #[test]
    fn a_subtree_trashed_here_stays_in_the_trash() {
        let home = home();
        let api = tree();
        home.import(&api, &[(ROOT, RootKind::Page)], false);
        pages::trash(&home.db.lock().unwrap(), home.dir.path(), ROOT).unwrap();

        let report = home.import(&api, &[(ROOT, RootKind::Page)], false);

        assert_eq!((report.pages, report.error.as_deref()), (0, None));
        assert_eq!(report.notes, vec![]);
        let trashed = |page: &str| Item {
            page: page.into(),
            text: "trashed".into(),
        };
        assert_eq!(report.skipped, vec![trashed("Root"), trashed("Sub")]);
        assert!(home.page(ROOT).trashed_at.is_some());
    }

    #[test]
    fn new_pages_under_a_page_kept_elsewhere_do_not_stop_the_import() {
        let home = home();
        let mut api = tree();
        home.import(&api, &[(ROOT, RootKind::Page)], false);
        let other = workspaces::create(&home.db.lock().unwrap(), home.dir.path(), "Other").unwrap();
        // Three new subpages in Notion, under a page that lives in the first workspace.
        let mut blocks = vec![];
        for n in 1..=3 {
            let id = format!("eeeeeeee-0000-4000-8000-00000000000{n}");
            blocks.push(json!({ "object": "block", "id": id, "type": "child_page",
                "has_children": false, "child_page": { "title": "New" } }));
            api.on(&format!("pages/{id}"), npage(&id, "New"));
            api.on(&format!("blocks/{id}/children"), list(json!([])));
        }
        api.on(&format!("blocks/{ROOT}/children"), list(json!(blocks)));
        let lone = "eeeeeeee-0000-4000-8000-000000000009";
        api.on(&format!("pages/{lone}"), npage(lone, "Lone"));
        api.on(&format!("blocks/{lone}/children"), list(json!([])));
        let root = |id: &str| Root {
            id: id.into(),
            kind: RootKind::Page,
            title: String::new(),
            icon: None,
        };
        let options = Options {
            workspace_id: other.id.clone(),
            roots: vec![root(ROOT), root(lone)],
            overwrite_edited: false,
        };

        let report = run(
            &api,
            &home.db,
            home.dir.path(),
            &options,
            &AtomicBool::new(false),
            &|_| {},
        );

        assert_eq!(report.error, None);
        assert_eq!(report.pages, 1);
        assert_eq!(
            report.skipped,
            vec![Item {
                page: "Root".into(),
                text: "elsewhere".into()
            }]
        );
    }

    #[test]
    fn an_unreadable_child_listing_loses_only_that_block() {
        let home = home();
        let mut api = tree();
        api.on(
            &format!("blocks/{ROOT}/children"),
            list(json!([
                para("b1", "hello"),
                { "object": "block", "id": "sb", "type": "synced_block", "has_children": true,
                  "synced_block": { "synced_from": { "block_id": "x" } } },
                para("b4", "after"),
            ])),
        );

        let report = home.import(&api, &[(ROOT, RootKind::Page)], false);

        assert_eq!(report.pages, 1);
        let content = home.page(ROOT).content;
        let texts: Vec<&str> = content
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|b| b["content"][0]["text"].as_str())
            .collect();
        assert_eq!(texts, vec!["hello", "after"]);
        assert_eq!(report.notes.len(), 1);
        assert!(
            report.notes[0]
                .text
                .starts_with("the contents of a synced_block could not be read"),
            "{:?}",
            report.notes
        );
    }

    #[test]
    fn progress_counts_what_is_done_against_what_has_been_found_so_far() {
        let home = home();
        let mut api = tree();
        database(&mut api);
        api.on(&format!("blocks/{SUB}/children"), list(json!([
            { "object": "block", "id": DB, "type": "child_database", "has_children": false, "child_database": { "title": "Tips" } }])));
        let seen = std::cell::RefCell::new(Vec::new());
        let roots = vec![Root {
            id: ROOT.into(),
            kind: RootKind::Page,
            title: String::new(),
            icon: None,
        }];
        let options = Options {
            workspace_id: home.ws.clone(),
            roots,
            overwrite_edited: false,
        };

        run(
            &api,
            &home.db,
            home.dir.path(),
            &options,
            &AtomicBool::new(false),
            &|p: &Progress| {
                seen.borrow_mut()
                    .push((p.done, p.found, p.current.to_owned()));
            },
        );

        // Root, then its subpage (found with it), then the database inside the subpage, then its two rows.
        assert_eq!(
            seen.into_inner(),
            vec![
                (1, 2, "Root".to_owned()),
                (2, 3, "Sub".to_owned()),
                (3, 5, "Tips".to_owned()),
                (4, 5, "tar".to_owned()),
                (5, 5, "empty".to_owned()),
            ]
        );
    }
}
