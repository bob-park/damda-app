//! Tags: one list per workspace in `tags.json` (the truth), indexed in `tags`; pages carry tag ids.

pub mod commands;
pub mod model;
pub mod repository;
pub mod store;

pub use model::Tag;

use crate::domain::pages::{self, PageMeta};
use crate::domain::workspaces;
use crate::shared::error::{AppError, AppResult};
use model::{COLORS, TagFile};
use rusqlite::Connection;
use std::path::{Path, PathBuf};

const MAX_NAME_CHARS: usize = 40;

fn clean_name(name: &str) -> AppResult<String> {
    let name = name.trim();
    if name.is_empty() || name.chars().count() > MAX_NAME_CHARS {
        return Err(AppError::InvalidInput(format!(
            "a tag name has 1 to {MAX_NAME_CHARS} characters"
        )));
    }
    Ok(name.to_string())
}

/// Writes the file, then the index: the file is the truth.
fn persist(conn: &Connection, ws_dir: &Path, ws_id: &str, file: &TagFile) -> AppResult<()> {
    store::write(ws_dir, file)?;
    repository::replace_all(conn, ws_id, &file.tags)
}

/// The workspace (id and folder) that owns tag `id`, with its tag file.
fn owner(conn: &Connection, notes: &Path, id: &str) -> AppResult<(String, PathBuf, TagFile)> {
    let ws_id = repository::workspace_of(conn, id)?
        .ok_or_else(|| AppError::NotFound(format!("tag {id}")))?;
    let dir = workspaces::store::dir_of(notes, &ws_id)?;
    let file = store::read(&dir)?;
    Ok((ws_id, dir, file))
}

pub fn list(conn: &Connection, ws_id: &str) -> AppResult<Vec<Tag>> {
    repository::list(conn, ws_id)
}

/// A new tag, or the existing one when the name is already taken (ignoring case).
pub fn create(conn: &Connection, notes: &Path, ws_id: &str, name: &str) -> AppResult<Tag> {
    let name = clean_name(name)?;
    let dir = workspaces::store::dir_of(notes, ws_id)?;
    let mut file = store::read(&dir)?;
    if let Some(existing) = file
        .tags
        .iter()
        .find(|t| t.name.to_lowercase() == name.to_lowercase())
    {
        return Ok(existing.clone());
    }
    let tag = Tag {
        id: uuid::Uuid::new_v4().hyphenated().to_string(),
        name,
        color: COLORS[file.tags.len() % COLORS.len()].to_string(),
        position: file.tags.iter().map(|t| t.position).fold(0.0, f64::max) + 1.0,
        extra: serde_json::Map::new(),
    };
    file.tags.push(tag.clone());
    persist(conn, &dir, ws_id, &file)?;
    Ok(tag)
}

pub fn update(
    conn: &Connection,
    notes: &Path,
    id: &str,
    name: Option<&str>,
    color: Option<&str>,
) -> AppResult<Tag> {
    let name = name.map(clean_name).transpose()?;
    if let Some(color) = color
        && !COLORS.contains(&color)
    {
        return Err(AppError::InvalidInput(format!("not a tag color: {color}")));
    }
    let (ws_id, dir, mut file) = owner(conn, notes, id)?;
    let tag = file
        .tags
        .iter_mut()
        .find(|t| t.id == id)
        .ok_or_else(|| AppError::NotFound(format!("tag {id}")))?;
    if let Some(name) = name {
        tag.name = name;
    }
    if let Some(color) = color {
        tag.color = color.to_string();
    }
    let updated = tag.clone();
    persist(conn, &dir, &ws_id, &file)?;
    Ok(updated)
}

/// Takes the tag off every page that has it, then removes it from the list.
pub fn delete(conn: &Connection, notes: &Path, id: &str) -> AppResult<()> {
    let (ws_id, dir, mut file) = owner(conn, notes, id)?;
    for page_id in repository::pages_with(conn, id)? {
        let tags = pages::get(conn, notes, &page_id)?
            .tags
            .into_iter()
            .filter(|t| t != id)
            .collect();
        pages::set_tags(conn, notes, &page_id, tags, false)?;
    }
    file.tags.retain(|t| t.id != id);
    persist(conn, &dir, &ws_id, &file)
}

/// Sets a page's tags to the given ids, in order; repeats and ids that are not tags of the
/// page's workspace are dropped. Ids the page already carries that the tag list does not know
/// (a tag made on another Mac whose `tags.json` has not arrived) are kept, in front.
pub fn set_page_tags(
    conn: &Connection,
    notes: &Path,
    page_id: &str,
    tag_ids: &[String],
) -> AppResult<PageMeta> {
    let ws_id = pages::get_meta(conn, page_id)?.workspace_id;
    let known = repository::list(conn, &ws_id)?;
    let mut tags: Vec<String> = pages::get(conn, notes, page_id)?
        .tags
        .into_iter()
        .filter(|id| !known.iter().any(|t| &t.id == id))
        .collect();
    for id in tag_ids {
        if known.iter().any(|t| &t.id == id) && !tags.contains(id) {
            tags.push(id.clone());
        }
    }
    pages::set_tags(conn, notes, page_id, tags, true)
}

/// Forgets the tag index of a workspace (its `tags.json` is not touched).
pub fn drop_index(conn: &Connection, ws_id: &str) -> AppResult<()> {
    repository::delete_workspace(conn, ws_id)
}

/// Makes the tag index of one workspace equal to its `tags.json`. A file that cannot be read
/// (half-synced, hand-edited, from a version we do not understand) is left alone with a
/// warning and the index keeps what it had: tags must never keep the notes from opening.
pub fn reindex(conn: &Connection, notes: &Path, ws_id: &str) -> AppResult<()> {
    match store::read(&workspaces::store::dir_of(notes, ws_id)?) {
        Ok(file) => repository::replace_all(conn, ws_id, &file.tags),
        Err(e) => {
            log::warn!("skipping tags.json of workspace {ws_id}: {e}");
            Ok(())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::{pages, workspaces};
    use crate::shared::db;
    use crate::shared::error::AppError;
    use rusqlite::Connection;
    use std::path::Path;

    fn setup() -> (Connection, tempfile::TempDir, String) {
        let dir = tempfile::tempdir().unwrap();
        let conn = db::open_in_memory().unwrap();
        workspaces::store::init(dir.path(), "Personal").unwrap();
        workspaces::reindex_all(&conn, dir.path()).unwrap();
        let ws = workspaces::list(&conn).unwrap()[0].id.clone();
        (conn, dir, ws)
    }

    fn page_file(notes: &Path, ws: &str, id: &str) -> String {
        let path = workspaces::store::dir_of(notes, ws)
            .unwrap()
            .join(format!("pages/{id}.json"));
        std::fs::read_to_string(path).unwrap()
    }

    #[test]
    fn create_trims_bounds_and_cycles_colors() {
        let (conn, dir, ws) = setup();
        let a = create(&conn, dir.path(), &ws, "  rust  ").unwrap();
        let b = create(&conn, dir.path(), &ws, "k8s").unwrap();
        assert_eq!((a.name.as_str(), a.color.as_str()), ("rust", "gray"));
        assert_eq!(b.color, "brown");
        assert!(b.position > a.position);
        for bad in ["", "  ", &"가".repeat(41)] {
            assert!(matches!(
                create(&conn, dir.path(), &ws, bad),
                Err(AppError::InvalidInput(_))
            ));
        }
        let names: Vec<String> = list(&conn, &ws)
            .unwrap()
            .into_iter()
            .map(|t| t.name)
            .collect();
        assert_eq!(names, vec!["rust", "k8s"]);
    }

    #[test]
    fn create_returns_the_existing_tag_for_the_same_name_ignoring_case() {
        let (conn, dir, ws) = setup();
        let a = create(&conn, dir.path(), &ws, "Rust").unwrap();
        assert_eq!(create(&conn, dir.path(), &ws, "rUST ").unwrap(), a);
        assert_eq!(list(&conn, &ws).unwrap().len(), 1);
    }

    #[test]
    fn update_renames_and_recolors_and_rejects_unknown_colors() {
        let (conn, dir, ws) = setup();
        let a = create(&conn, dir.path(), &ws, "rust").unwrap();
        let renamed = update(&conn, dir.path(), &a.id, Some("Rust lang"), None).unwrap();
        assert_eq!(
            (renamed.name.as_str(), renamed.color.as_str()),
            ("Rust lang", "gray")
        );
        assert_eq!(
            update(&conn, dir.path(), &a.id, None, Some("red"))
                .unwrap()
                .color,
            "red"
        );
        assert!(matches!(
            update(&conn, dir.path(), &a.id, None, Some("#ff0000")),
            Err(AppError::InvalidInput(_))
        ));
        assert_eq!(
            store::read(&workspaces::store::dir_of(dir.path(), &ws).unwrap())
                .unwrap()
                .tags[0]
                .name,
            "Rust lang"
        );
    }

    #[test]
    fn set_page_tags_drops_unknown_ids_and_duplicates() {
        let (conn, dir, ws) = setup();
        let a = create(&conn, dir.path(), &ws, "a").unwrap().id;
        let b = create(&conn, dir.path(), &ws, "b").unwrap().id;
        let page = pages::create(&conn, dir.path(), &ws, None).unwrap().id;

        let ids = vec![b.clone(), "nope".to_string(), a.clone(), b.clone()];
        let meta = set_page_tags(&conn, dir.path(), &page, &ids).unwrap();
        assert_eq!(meta.tags, vec![b.clone(), a.clone()]);
        assert_eq!(pages::list(&conn, &ws).unwrap()[0].tags, vec![b, a]);
    }

    #[test]
    fn delete_removes_the_tag_from_every_page_file() {
        let (conn, dir, ws) = setup();
        let a = create(&conn, dir.path(), &ws, "a").unwrap().id;
        let b = create(&conn, dir.path(), &ws, "b").unwrap().id;
        let p1 = pages::create(&conn, dir.path(), &ws, None).unwrap().id;
        let p2 = pages::create(&conn, dir.path(), &ws, None).unwrap().id;
        set_page_tags(&conn, dir.path(), &p1, &[a.clone(), b.clone()]).unwrap();
        set_page_tags(&conn, dir.path(), &p2, &[a.clone()]).unwrap();
        let edited = pages::get(&conn, dir.path(), &p1).unwrap().updated_at;

        delete(&conn, dir.path(), &a).unwrap();

        assert_eq!(
            pages::get(&conn, dir.path(), &p1).unwrap().tags,
            vec![b.clone()]
        );
        assert!(pages::get(&conn, dir.path(), &p2).unwrap().tags.is_empty());
        assert!(!page_file(dir.path(), &ws, &p2).contains(&a));
        // Losing a tag is not an edit of the page.
        assert_eq!(
            pages::get(&conn, dir.path(), &p1).unwrap().updated_at,
            edited
        );
        let left: Vec<String> = list(&conn, &ws)
            .unwrap()
            .into_iter()
            .map(|t| t.id)
            .collect();
        assert_eq!(left, vec![b]);
    }

    #[test]
    fn an_unknown_tag_id_in_a_page_file_survives_other_edits() {
        let (conn, dir, ws) = setup();
        let page = pages::create(&conn, dir.path(), &ws, None).unwrap().id;
        let foreign = "9b6f1a52-3c4d-4e5f-8a9b-0c1d2e3f4a5b";
        pages::set_tags(&conn, dir.path(), &page, vec![foreign.to_string()], false).unwrap();

        pages::rename(&conn, dir.path(), &page, "Renamed").unwrap();
        assert!(page_file(dir.path(), &ws, &page).contains(foreign));
    }

    #[test]
    fn reindex_rebuilds_tags_and_page_tags_from_files() {
        let (conn, dir, ws) = setup();
        let a = create(&conn, dir.path(), &ws, "a").unwrap();
        let page = pages::create(&conn, dir.path(), &ws, None).unwrap().id;
        set_page_tags(&conn, dir.path(), &page, &[a.id.clone()]).unwrap();

        let fresh = db::open_in_memory().unwrap();
        workspaces::reindex_all(&fresh, dir.path()).unwrap();
        assert_eq!(list(&fresh, &ws).unwrap(), vec![a.clone()]);
        assert_eq!(pages::list(&fresh, &ws).unwrap()[0].tags, vec![a.id]);
    }

    #[test]
    fn tags_are_separate_per_workspace() {
        let (conn, dir, ws) = setup();
        let other = workspaces::create(&conn, dir.path(), "Work").unwrap().id;
        let a = create(&conn, dir.path(), &ws, "shared name").unwrap();
        let b = create(&conn, dir.path(), &other, "shared name").unwrap();
        assert_ne!(a.id, b.id);
        assert_eq!(list(&conn, &other).unwrap(), vec![b]);

        // A page cannot carry a tag of another workspace.
        let page = pages::create(&conn, dir.path(), &other, None).unwrap().id;
        assert!(
            set_page_tags(&conn, dir.path(), &page, &[a.id])
                .unwrap()
                .tags
                .is_empty()
        );
    }

    #[test]
    fn unknown_fields_in_tags_json_survive_a_rewrite() {
        let (conn, dir, ws) = setup();
        let ws_dir = workspaces::store::dir_of(dir.path(), &ws).unwrap();
        std::fs::write(
            ws_dir.join("tags.json"),
            r#"{"tags":[{"id":"9b6f1a52-3c4d-4e5f-8a9b-0c1d2e3f4a5b","name":"old","color":"blue","position":1.0,"emoji":"🦀"}],"schema":2}"#,
        )
        .unwrap();
        workspaces::reindex_all(&conn, dir.path()).unwrap();
        create(&conn, dir.path(), &ws, "new").unwrap();

        let raw = std::fs::read_to_string(ws_dir.join("tags.json")).unwrap();
        assert!(raw.contains("🦀") && raw.contains("\"schema\": 2"), "{raw}");
        assert_eq!(list(&conn, &ws).unwrap().len(), 2);
    }

    #[test]
    fn an_unreadable_tags_file_does_not_stop_reindexing() {
        let (conn, dir, ws) = setup();
        let page = pages::create(&conn, dir.path(), &ws, None).unwrap().id;
        let ws_dir = workspaces::store::dir_of(dir.path(), &ws).unwrap();
        for broken in [
            "{\"tags\":",
            r#"{"tags":[{"id":"x","name":"no color"}]}"#,
            "[]",
        ] {
            std::fs::write(ws_dir.join("tags.json"), broken).unwrap();
            workspaces::reindex_all(&conn, dir.path()).unwrap();
            assert_eq!(pages::list(&conn, &ws).unwrap()[0].id, page, "{broken}");
            // The file is left for a person (or a newer version) to sort out.
            assert_eq!(
                std::fs::read_to_string(ws_dir.join("tags.json")).unwrap(),
                broken
            );
        }
    }

    #[test]
    fn set_page_tags_keeps_ids_the_tag_list_does_not_know() {
        let (conn, dir, ws) = setup();
        let a = create(&conn, dir.path(), &ws, "a").unwrap().id;
        let page = pages::create(&conn, dir.path(), &ws, None).unwrap().id;
        let foreign = "9b6f1a52-3c4d-4e5f-8a9b-0c1d2e3f4a5b".to_string();
        pages::set_tags(&conn, dir.path(), &page, vec![foreign.clone()], false).unwrap();

        // The picker only knows `a`; the id from elsewhere must survive the save.
        let meta = set_page_tags(&conn, dir.path(), &page, &[a.clone()]).unwrap();
        assert_eq!(meta.tags, vec![foreign.clone(), a]);
        assert_eq!(
            set_page_tags(&conn, dir.path(), &page, &[]).unwrap().tags,
            vec![foreign]
        );
    }
}

/// Tags work as in Notion now: a database has a multi-select column, and pages have no tags of
/// their own. Moves one workspace's page tags there, on the files:
///
/// - a database's old "tags" column becomes a multi-select whose options are the tags its rows
///   use (same ids, names and colors), and each row's tags become its value in that column;
/// - a database without such a column gets one (named `column_name`, shown in every view) when
///   its rows have tags;
/// - every page's tags move to `extra.legacyTags` and `tags.json` stays: nothing is deleted, the
///   tags of pages outside databases are only no longer shown.
///
/// Safe to run again and again, which it is: at every start and whenever files arrive from
/// another Mac. A row that turns up later joins the same column. Until `tags.json` is there
/// nothing is touched, and a row's tag the list does not know stays on the row for a later run.
/// Databases are written before their rows, so a run cut short is finished by the next one.
pub fn into_properties(ws_dir: &Path, column_name: &str) -> AppResult<()> {
    use serde_json::{Value, json};
    use std::collections::HashMap;

    let pages = pages::store::read_all(ws_dir)?;
    if pages
        .iter()
        .all(|p| p.tags.is_empty() && !has_tags_column(p))
    {
        return Ok(());
    }
    // Without the list the tags have no names yet (iCloud may bring it after the pages).
    if !ws_dir.join("tags.json").exists() {
        return Ok(());
    }
    let known = store::read(ws_dir)?.tags;
    let mut databases: Vec<pages::Page> = Vec::new();
    let mut changed: HashMap<String, pages::Page> = HashMap::new();

    for db in pages.iter().filter(|p| p.database.is_some()) {
        let rows: Vec<&pages::Page> = pages
            .iter()
            .filter(|p| p.parent_id.as_deref() == Some(&db.id))
            .collect();
        let used: Vec<&Tag> = known
            .iter()
            .filter(|t| rows.iter().any(|r| r.tags.contains(&t.id)))
            .collect();
        if used.is_empty() && !has_tags_column(db) {
            continue;
        }
        let mut def = db.database.clone().unwrap_or_default();
        let mut props: Vec<Value> = def["properties"].as_array().cloned().unwrap_or_default();
        // The old column, else the column an earlier run made, else a new one.
        let at = props.iter().position(|p| p["type"] == "tags").or_else(|| {
            props
                .iter()
                .position(|p| p["id"] == "tags" && p["type"] == "multiSelect")
        });
        let at = match at {
            Some(at) => at,
            None => {
                let id = if props.iter().any(|p| p["id"] == "tags") {
                    uuid::Uuid::new_v4().to_string()
                } else {
                    "tags".to_owned()
                };
                // A column no view lists would be there and never seen.
                for view in def["views"].as_array_mut().into_iter().flatten() {
                    if let Some(visible) = view["visible"].as_array_mut() {
                        visible.push(json!(id));
                    }
                }
                props.push(
                    json!({ "id": id, "name": column_name, "type": "multiSelect", "options": [] }),
                );
                props.len() - 1
            }
        };
        let mut options: Vec<Value> = props[at]["options"].as_array().cloned().unwrap_or_default();
        for tag in &used {
            if !options.iter().any(|o| o["id"] == tag.id.as_str()) {
                options.push(json!({ "id": tag.id, "name": tag.name, "color": tag.color }));
            }
        }
        props[at]["type"] = json!("multiSelect");
        props[at]["options"] = Value::Array(options);
        let column = props[at]["id"].as_str().unwrap_or("tags").to_owned();
        def["properties"] = Value::Array(props);
        if db.database.as_ref() != Some(&def) {
            let mut db = db.clone();
            db.database = Some(def);
            databases.push(db);
        }

        for row in rows {
            let (mine, unknown): (Vec<String>, Vec<String>) = row
                .tags
                .iter()
                .cloned()
                .partition(|id| used.iter().any(|t| &t.id == id));
            if mine.is_empty() {
                continue;
            }
            let mut row = row.clone();
            let mut values: Vec<Value> = row
                .properties
                .get(&column)
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default();
            for id in &mine {
                if !values.iter().any(|v| v == id.as_str()) {
                    values.push(json!(id));
                }
            }
            row.properties.insert(column.clone(), Value::Array(values));
            set_aside(&mut row, mine);
            // What the list does not know yet stays, for a later run.
            row.tags = unknown;
            changed.insert(row.id.clone(), row);
        }
    }

    let is_database = |id: &str| pages.iter().any(|p| p.id == id && p.database.is_some());
    for page in &pages {
        let is_row = page.parent_id.as_deref().is_some_and(is_database);
        if page.tags.is_empty() || is_row || changed.contains_key(&page.id) {
            continue;
        }
        // Not a row: its tags have nowhere to go, and are kept aside.
        let mut page = databases
            .iter()
            .find(|d| d.id == page.id)
            .cloned()
            .unwrap_or_else(|| page.clone());
        let tags = std::mem::take(&mut page.tags);
        set_aside(&mut page, tags);
        match databases.iter_mut().find(|d| d.id == page.id) {
            Some(db) => *db = page,
            None => {
                changed.insert(page.id.clone(), page);
            }
        }
    }

    for page in databases.iter().chain(changed.values()) {
        pages::store::write(ws_dir, page)?;
    }
    Ok(())
}

/// `into_properties` for every workspace of the notes folder. A workspace that fails is logged
/// and left for the next run; it never stops the caller.
pub fn into_properties_everywhere(notes: &Path, column_name: &str) {
    let Ok(all) = workspaces::store::read_all(notes) else {
        return;
    };
    for ws in all {
        let moved = workspaces::store::dir_of(notes, &ws.id)
            .and_then(|dir| into_properties(&dir, column_name));
        if let Err(e) = moved {
            log::warn!(
                "could not move the tags of workspace {} into its databases: {e}",
                ws.id
            );
        }
    }
}

/// Adds tag ids to the page's `legacyTags`, each once.
fn set_aside(page: &mut pages::Page, ids: Vec<String>) {
    use serde_json::{Value, json};
    let mut kept: Vec<Value> = page
        .extra
        .get("legacyTags")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    for id in ids {
        if !kept.iter().any(|v| v == id.as_str()) {
            kept.push(json!(id));
        }
    }
    page.extra.insert("legacyTags".into(), Value::Array(kept));
}

fn has_tags_column(page: &pages::Page) -> bool {
    page.database.as_ref().is_some_and(|d| {
        d["properties"]
            .as_array()
            .is_some_and(|ps| ps.iter().any(|p| p["type"] == "tags"))
    })
}

#[cfg(test)]
mod into_properties_tests {
    use super::*;
    use crate::domain::pages::{Page, store as page_store};
    use serde_json::{Value, json};

    const WS: &str = "aaaaaaaa-0000-4000-8000-0000000000ff";
    const DB: &str = "bbbbbbbb-0000-4000-8000-000000000001";
    const DB2: &str = "bbbbbbbb-0000-4000-8000-000000000002";
    const ROW1: &str = "cccccccc-0000-4000-8000-000000000001";
    const ROW2: &str = "cccccccc-0000-4000-8000-000000000002";
    const ROW3: &str = "cccccccc-0000-4000-8000-000000000003";
    const LOOSE: &str = "dddddddd-0000-4000-8000-000000000001";
    const T_RUST: &str = "eeeeeeee-0000-4000-8000-000000000001";
    const T_TIPS: &str = "eeeeeeee-0000-4000-8000-000000000002";
    const T_IDLE: &str = "eeeeeeee-0000-4000-8000-000000000003";

    fn page(id: &str, parent: Option<&str>, tags: &[&str], database: Option<Value>) -> Page {
        serde_json::from_value(json!({
            "id": id, "parentId": parent, "title": id, "kind": if database.is_some() { "database" } else { "page" },
            "position": 1.0, "createdAt": 1, "updatedAt": 2, "tags": tags, "database": database, "content": [],
        }))
        .unwrap()
    }

    fn tag_file() -> TagFile {
        let tag = |id: &str, name: &str, color: &str, position: f64| {
            serde_json::from_value::<Tag>(
                json!({ "id": id, "name": name, "color": color, "position": position }),
            )
            .unwrap()
        };
        TagFile {
            tags: vec![
                tag(T_RUST, "rust", "blue", 1.0),
                tag(T_TIPS, "tips", "green", 2.0),
                tag(T_IDLE, "idle", "red", 3.0),
            ],
            ..TagFile::default()
        }
    }

    fn read(dir: &Path, id: &str) -> Page {
        page_store::read(dir, id).unwrap()
    }

    #[test]
    fn page_tags_become_multi_select_values_of_their_database() {
        let notes = tempfile::tempdir().unwrap();
        let ws_dir = notes.path().join("workspaces").join(WS);
        page_store::init(&ws_dir).unwrap();
        store::write(&ws_dir, &tag_file()).unwrap();
        // A database with the old "tags" column, and one without any tag column.
        let with_column = json!({ "properties": [{ "id": "title", "name": "Name", "type": "title" }, { "id": "tags", "name": "태그", "type": "tags" }],
            "views": [{ "id": "v", "name": "Table", "type": "table", "visible": ["title", "tags"], "filters": [], "sorts": [] }] });
        let without = json!({ "properties": [{ "id": "title", "name": "Name", "type": "title" }], "views": [] });
        for p in [
            page(DB, None, &[T_IDLE], Some(with_column)),
            page(ROW1, Some(DB), &[T_TIPS, T_RUST], None),
            page(ROW2, Some(DB), &[], None),
            page(DB2, None, &[], Some(without)),
            page(
                ROW3,
                Some(DB2),
                &[T_RUST, "ffffffff-0000-4000-8000-000000000009"],
                None,
            ),
            page(LOOSE, None, &[T_RUST], None),
        ] {
            page_store::write(&ws_dir, &p).unwrap();
        }

        into_properties(&ws_dir, "태그").unwrap();

        // The column became a multi-select whose options are the tags its rows use, in tag order.
        let db = read(&ws_dir, DB).database.unwrap();
        assert_eq!(
            db["properties"][1],
            json!({ "id": "tags", "name": "태그", "type": "multiSelect", "options": [
                { "id": T_RUST, "name": "rust", "color": "blue" }, { "id": T_TIPS, "name": "tips", "color": "green" }] })
        );
        assert_eq!(
            read(&ws_dir, ROW1).properties["tags"],
            json!([T_TIPS, T_RUST])
        );
        assert!(read(&ws_dir, ROW2).properties.get("tags").is_none());
        // A database without a tag column gets one when its rows had tags; unknown ids are left out.
        let db2 = read(&ws_dir, DB2).database.unwrap();
        assert_eq!(db2["properties"][1]["type"], "multiSelect");
        assert_eq!(db2["properties"][1]["name"], "태그");
        let prop = db2["properties"][1]["id"].as_str().unwrap().to_owned();
        assert_eq!(read(&ws_dir, ROW3).properties[&prop], json!([T_RUST]));
        assert_eq!(db2["properties"][1]["options"].as_array().unwrap().len(), 1);
        // Nothing carries page tags any more; what they were is kept aside, never deleted.
        for id in [DB, ROW1, LOOSE] {
            let p = read(&ws_dir, id);
            assert!(p.tags.is_empty(), "{id}");
            assert!(p.extra.contains_key("legacyTags"), "{id}");
        }
        // The id the list does not know stays on its row.
        assert_eq!(
            read(&ws_dir, ROW3).tags,
            vec!["ffffffff-0000-4000-8000-000000000009".to_owned()]
        );
        assert_eq!(read(&ws_dir, LOOSE).extra["legacyTags"], json!([T_RUST]));
        assert_eq!(store::read(&ws_dir).unwrap(), tag_file());

        // Running it again changes nothing.
        let before =
            std::fs::read_to_string(ws_dir.join("pages").join(format!("{ROW1}.json"))).unwrap();
        into_properties(&ws_dir, "태그").unwrap();
        assert_eq!(
            std::fs::read_to_string(ws_dir.join("pages").join(format!("{ROW1}.json"))).unwrap(),
            before
        );
    }

    fn setup(pages: Vec<Page>, with_tag_file: bool) -> (tempfile::TempDir, std::path::PathBuf) {
        let notes = tempfile::tempdir().unwrap();
        let ws_dir = notes.path().join("workspaces").join(WS);
        page_store::init(&ws_dir).unwrap();
        if with_tag_file {
            store::write(&ws_dir, &tag_file()).unwrap();
        }
        for p in pages {
            page_store::write(&ws_dir, &p).unwrap();
        }
        (notes, ws_dir)
    }

    fn old_db() -> Value {
        json!({ "properties": [{ "id": "title", "name": "Name", "type": "title" }, { "id": "tags", "name": "태그", "type": "tags" }],
            "views": [{ "id": "v", "name": "Table", "type": "table", "visible": ["title", "tags"], "filters": [], "sorts": [] }] })
    }

    fn columns(dir: &Path, id: &str) -> Vec<Value> {
        read(dir, id).database.unwrap()["properties"]
            .as_array()
            .unwrap()
            .clone()
    }

    #[test]
    fn a_row_that_arrives_later_joins_the_same_column() {
        let (_notes, ws_dir) = setup(
            vec![
                page(DB, None, &[], Some(old_db())),
                page(ROW1, Some(DB), &[T_RUST], None),
            ],
            true,
        );
        into_properties(&ws_dir, "태그").unwrap();
        // Synced from another Mac afterwards, still in the old shape.
        page_store::write(&ws_dir, &page(ROW2, Some(DB), &[T_TIPS, T_RUST], None)).unwrap();

        into_properties(&ws_dir, "태그").unwrap();

        let cols = columns(&ws_dir, DB);
        assert_eq!(cols.len(), 2, "no second tags column: {cols:?}");
        let names: Vec<&str> = cols[1]["options"]
            .as_array()
            .unwrap()
            .iter()
            .map(|o| o["name"].as_str().unwrap())
            .collect();
        assert_eq!(names, vec!["rust", "tips"]);
        assert_eq!(
            read(&ws_dir, ROW2).properties["tags"],
            json!([T_TIPS, T_RUST])
        );
        assert_eq!(read(&ws_dir, ROW1).properties["tags"], json!([T_RUST]));
    }

    #[test]
    fn nothing_is_converted_until_the_tag_list_is_there() {
        // iCloud has brought the pages but not yet tags.json: the names are unknown.
        let (_notes, ws_dir) = setup(
            vec![
                page(DB, None, &[], Some(old_db())),
                page(ROW1, Some(DB), &[T_RUST], None),
                page(LOOSE, None, &[T_TIPS], None),
            ],
            false,
        );

        into_properties(&ws_dir, "태그").unwrap();

        assert_eq!(read(&ws_dir, ROW1).tags, vec![T_RUST.to_owned()]);
        assert_eq!(columns(&ws_dir, DB)[1]["type"], "tags");
        assert_eq!(read(&ws_dir, LOOSE).tags, vec![T_TIPS.to_owned()]);

        // Once it arrives, the next run converts.
        store::write(&ws_dir, &tag_file()).unwrap();
        into_properties(&ws_dir, "태그").unwrap();
        assert_eq!(read(&ws_dir, ROW1).properties["tags"], json!([T_RUST]));
        assert_eq!(columns(&ws_dir, DB)[1]["options"][0]["name"], "rust");
    }

    #[test]
    fn a_tag_the_list_does_not_know_stays_on_the_row_for_a_later_run() {
        let unknown = "ffffffff-0000-4000-8000-000000000009";
        let (_notes, ws_dir) = setup(
            vec![
                page(DB, None, &[], Some(old_db())),
                page(ROW1, Some(DB), &[T_RUST, unknown], None),
            ],
            true,
        );

        into_properties(&ws_dir, "태그").unwrap();

        let row = read(&ws_dir, ROW1);
        assert_eq!(row.properties["tags"], json!([T_RUST]));
        assert_eq!(row.tags, vec![unknown.to_owned()]);
        assert_eq!(row.extra["legacyTags"], json!([T_RUST]));
    }

    #[test]
    fn a_new_tags_column_is_shown_in_every_view() {
        let no_column = json!({ "properties": [{ "id": "title", "name": "Name", "type": "title" }],
            "views": [{ "id": "v", "name": "Table", "type": "table", "visible": ["title"], "filters": [], "sorts": [] },
                      { "id": "w", "name": "List", "type": "list", "visible": [], "filters": [], "sorts": [] }] });
        let (_notes, ws_dir) = setup(
            vec![
                page(DB, None, &[], Some(no_column)),
                page(ROW1, Some(DB), &[T_RUST], None),
            ],
            true,
        );

        into_properties(&ws_dir, "태그").unwrap();

        let db = read(&ws_dir, DB).database.unwrap();
        assert_eq!(db["views"][0]["visible"], json!(["title", "tags"]));
        assert_eq!(db["views"][1]["visible"], json!(["tags"]));
    }
}
