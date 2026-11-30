//! Pages: one JSON file per page (the source of truth) plus a rebuildable SQLite index.
//!
//! Every mutation writes the file first and the index second, so a crash in between
//! leaves the truth intact and `reindex` repairs the rest. Callers address a page by id;
//! which workspace folder holds it comes from the index.

pub mod attachments;
pub mod commands;
pub mod model;
pub mod repository;
pub mod store;

pub use model::{Page, PageKind, PageMeta};

use crate::domain::storage::tracker;
use crate::domain::{search, workspaces};
use crate::shared::error::{AppError, AppResult};
use rusqlite::Connection;
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

const MAX_TITLE_CHARS: usize = 500;
/// Below this distance between two siblings, a midpoint is no longer trusted.
const MIN_GAP: f64 = 1e-6;

fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as i64)
}

/// The indexed page, or `NotFound`.
pub fn get_meta(conn: &Connection, id: &str) -> AppResult<PageMeta> {
    meta_of(conn, id)
}

fn meta_of(conn: &Connection, id: &str) -> AppResult<PageMeta> {
    repository::get_meta(conn, id)?.ok_or_else(|| AppError::NotFound(format!("page {id}")))
}

/// The option names of the database `page` is a row of (empty for any other page).
fn option_names_for(conn: &Connection, root: &Path, page: &Page) -> search::OptionNames {
    // The index answers "is it a row?" without a file read: this runs on every save.
    let parent = page
        .parent_id
        .as_deref()
        .filter(|id| meta_of(conn, id).is_ok_and(|m| m.kind == PageKind::Database))
        .and_then(|id| store::read(root, id).ok());
    search::option_names(parent.as_ref().and_then(|p| p.database.as_ref()))
}

/// The workspace id and folder that hold page `id`.
fn locate(conn: &Connection, notes: &Path, id: &str) -> AppResult<(String, PathBuf)> {
    let ws_id = meta_of(conn, id)?.workspace_id;
    let dir = workspaces::store::dir_of(notes, &ws_id)?;
    Ok((ws_id, dir))
}

/// Reads the page file, applies `change`, stamps `updated_at`, writes the file, then the index.
fn mutate(
    conn: &Connection,
    notes: &Path,
    id: &str,
    change: impl FnOnce(&mut Page),
) -> AppResult<PageMeta> {
    let (ws_id, root) = locate(conn, notes, id)?;
    let mut page = store::read_for_update(&root, id, now() as u64)?;
    change(&mut page);
    page.updated_at = now();
    store::write(&root, &page)?;
    let meta = page.meta(&ws_id);
    repository::upsert(conn, &meta)?;
    search::index_page(conn, &ws_id, &page, &option_names_for(conn, &root, &page))?;
    Ok(meta)
}

/// A page brought in from elsewhere (the Notion import), written whole.
pub struct Imported {
    pub id: String,
    pub parent_id: Option<String>,
    pub title: String,
    pub icon: Option<String>,
    pub kind: PageKind,
    pub created_at: i64,
    pub updated_at: i64,
    pub cover: Option<String>,
    pub database: Option<serde_json::Value>,
    pub properties: serde_json::Map<String, serde_json::Value>,
    pub content: serde_json::Value,
    pub extra: serde_json::Map<String, serde_json::Value>,
}

/// Writes an imported page under its own id with one file write, then indexes it. A new page
/// goes last among its siblings; an existing one keeps its place, tags and trash state.
pub fn import(conn: &Connection, notes: &Path, ws_id: &str, page: Imported) -> AppResult<PageMeta> {
    workspaces::require(conn, ws_id)?;
    require_parent(conn, ws_id, page.parent_id.as_deref())?;
    let root = workspaces::store::dir_of(notes, ws_id)?;
    let existing = match meta_of(conn, &page.id) {
        Ok(meta) if meta.workspace_id != ws_id => {
            return Err(AppError::InvalidInput(
                "the page is in another workspace".into(),
            ));
        }
        Ok(meta) => Some(meta),
        Err(AppError::NotFound(_)) => None,
        Err(e) => return Err(e),
    };
    let position = match &existing {
        Some(meta) if meta.parent_id == page.parent_id => meta.position,
        _ => {
            let last = repository::siblings(conn, ws_id, page.parent_id.as_deref())?
                .last()
                .map(|s| s.position);
            last.unwrap_or(0.0) + 1.0
        }
    };
    // What `tags::into_properties` set aside on the page it replaces is not Notion's to drop.
    let mut extra = page.extra;
    if existing.is_some()
        && let Ok(old) = store::read(&root, &page.id)
        && let Some(kept) = old.extra.get("legacyTags")
    {
        extra.entry("legacyTags").or_insert_with(|| kept.clone());
    }
    let page = Page {
        id: page.id,
        parent_id: page.parent_id,
        title: page.title,
        icon: page.icon,
        kind: page.kind,
        position,
        created_at: page.created_at,
        updated_at: page.updated_at,
        trashed_at: existing.as_ref().and_then(|m| m.trashed_at),
        cover: page.cover,
        tags: existing.map(|m| m.tags).unwrap_or_default(),
        database: page.database,
        properties: page.properties,
        content: page.content,
        extra,
    };
    store::write(&root, &page)?;
    let meta = page.meta(ws_id);
    repository::upsert(conn, &meta)?;
    search::index_page(conn, ws_id, &page, &option_names_for(conn, &root, &page))?;
    Ok(meta)
}

/// Stores a file for a page that `import` is about to write (it need not be indexed yet).
pub fn import_attachment(
    notes: &Path,
    ws_id: &str,
    page_id: &str,
    name: &str,
    bytes: &[u8],
) -> AppResult<String> {
    attachments::save(
        &workspaces::store::dir_of(notes, ws_id)?,
        page_id,
        name,
        bytes,
    )
}

/// After an import rewrote a page: removes the files of its previous version.
pub fn import_retain_attachments(
    notes: &Path,
    ws_id: &str,
    page_id: &str,
    keep: &[String],
) -> AppResult<()> {
    attachments::retain(&workspaces::store::dir_of(notes, ws_id)?, page_id, keep)
}

/// Makes the index of one workspace equal to its page files. Returns the number of pages.
pub fn reindex(conn: &Connection, notes: &Path, ws_id: &str) -> AppResult<usize> {
    let root = workspaces::store::dir_of(notes, ws_id)?;
    store::init(&root)?;
    let pages = store::read_all(&root)?;
    let tx = conn.unchecked_transaction()?;
    for page in &pages {
        repository::upsert(&tx, &page.meta(ws_id))?;
        let parent = page
            .parent_id
            .as_deref()
            .and_then(|id| pages.iter().find(|p| p.id == id));
        let names = search::option_names(parent.and_then(|p| p.database.as_ref()));
        search::index_page(&tx, ws_id, page, &names)?;
    }
    // By file name, not by what parsed: a page whose file is half-synced right now is still a
    // page, and its row must outlive this pass.
    let on_disk = store::ids_on_disk(&root)?;
    let keep: HashSet<&str> = on_disk.iter().map(String::as_str).collect();
    repository::delete_missing(&tx, ws_id, &keep)?;
    search::prune(&tx, ws_id)?;
    tx.commit()?;
    Ok(pages.len())
}

pub fn list(conn: &Connection, ws_id: &str) -> AppResult<Vec<PageMeta>> {
    repository::list(conn, ws_id)
}

/// Forgets every index row of a workspace's pages (the files are not touched).
pub fn drop_index(conn: &Connection, ws_id: &str) -> AppResult<()> {
    repository::delete_workspace(conn, ws_id)
}

/// The folder of the workspace that holds page `id`. With `read_in`, lets a caller read the
/// file without holding the database: a file iCloud has not downloaded can take a while.
pub fn folder_of(conn: &Connection, notes: &Path, id: &str) -> AppResult<PathBuf> {
    Ok(locate(conn, notes, id)?.1)
}

pub fn read_in(folder: &Path, id: &str) -> AppResult<Page> {
    store::read(folder, id)
}

pub fn get(conn: &Connection, notes: &Path, id: &str) -> AppResult<Page> {
    let (_, root) = locate(conn, notes, id)?;
    store::read(&root, id)
}

/// `parent_id`, when given, must be an indexed page of `ws_id`.
fn require_parent(conn: &Connection, ws_id: &str, parent_id: Option<&str>) -> AppResult<()> {
    let Some(pid) = parent_id else {
        return Ok(());
    };
    let parent = meta_of(conn, pid)?;
    if parent.workspace_id != ws_id {
        return Err(AppError::InvalidInput(
            "the parent page is in another workspace".into(),
        ));
    }
    if parent.trashed_at.is_some() {
        return Err(AppError::InvalidInput(
            "the parent page is in the trash".into(),
        ));
    }
    Ok(())
}

/// A new empty page in `ws_id`, placed after its last sibling.
pub fn create(
    conn: &Connection,
    notes: &Path,
    ws_id: &str,
    parent_id: Option<&str>,
) -> AppResult<Page> {
    workspaces::require(conn, ws_id)?;
    require_parent(conn, ws_id, parent_id)?;
    let root = workspaces::store::dir_of(notes, ws_id)?;
    let last = repository::siblings(conn, ws_id, parent_id)?
        .last()
        .map(|s| s.position);
    let at = now();
    let page = Page {
        id: uuid::Uuid::new_v4().hyphenated().to_string(),
        parent_id: parent_id.map(str::to_string),
        title: String::new(),
        icon: None,
        kind: PageKind::Page,
        position: last.unwrap_or(0.0) + 1.0,
        created_at: at,
        updated_at: at,
        trashed_at: None,
        cover: None,
        tags: Vec::new(),
        database: None,
        properties: serde_json::Map::new(),
        content: serde_json::Value::Array(Vec::new()),
        extra: serde_json::Map::new(),
    };
    store::write(&root, &page)?;
    repository::upsert(conn, &page.meta(ws_id))?;
    search::index_page(conn, ws_id, &page, &option_names_for(conn, &root, &page))?;
    Ok(page)
}

const MAX_DB_PROPERTIES: usize = 200;
const MAX_DB_VIEWS: usize = 50;
const MAX_DB_BYTES: usize = 256 * 1024;
const MAX_ROW_KEYS: usize = 200;
const MAX_VALUE_BYTES: usize = 16 * 1024;

/// Checks the outline of a database definition and nothing more: an object whose
/// `properties` and `views` are arrays of objects with a string `id`, within the size limits.
/// What a property type or a filter means is the frontend's business.
fn check_database(database: &serde_json::Value) -> AppResult<()> {
    let bad = |why: &str| AppError::InvalidInput(format!("not a database definition: {why}"));
    let list = |key: &str, max: usize| -> AppResult<()> {
        let items = database
            .get(key)
            .and_then(serde_json::Value::as_array)
            .ok_or_else(|| bad(&format!("`{key}` must be an array")))?;
        if items.len() > max {
            return Err(bad(&format!("too many {key}")));
        }
        if items
            .iter()
            .any(|item| !item.get("id").is_some_and(serde_json::Value::is_string))
        {
            return Err(bad(&format!("every entry of `{key}` needs a string id")));
        }
        Ok(())
    };
    if !database.is_object() {
        return Err(bad("must be an object"));
    }
    list("properties", MAX_DB_PROPERTIES)?;
    list("views", MAX_DB_VIEWS)?;
    if database.to_string().len() > MAX_DB_BYTES {
        return Err(bad("too large"));
    }
    Ok(())
}

/// A new database page: a page of kind `database` carrying `database`. Its rows are its
/// child pages, created like any other page.
pub fn create_database(
    conn: &Connection,
    notes: &Path,
    ws_id: &str,
    parent_id: Option<&str>,
    database: serde_json::Value,
) -> AppResult<Page> {
    check_database(&database)?;
    let id = create(conn, notes, ws_id, parent_id)?.id;
    mutate(conn, notes, &id, |p| {
        p.kind = PageKind::Database;
        p.database = Some(database);
    })?;
    get(conn, notes, &id)
}

/// Replaces the definition of a database page.
pub fn set_database(
    conn: &Connection,
    notes: &Path,
    id: &str,
    database: serde_json::Value,
) -> AppResult<Page> {
    check_database(&database)?;
    if meta_of(conn, id)?.kind != PageKind::Database {
        return Err(AppError::InvalidInput("the page is not a database".into()));
    }
    let before = search::option_names(get(conn, notes, id)?.database.as_ref());
    let meta = mutate(conn, notes, id, |p| p.database = Some(database.clone()))?;
    // The rows are found by their options' names. Only when those changed (not for a sort or a
    // filter) are the rows indexed again, and then in one transaction.
    let names = search::option_names(Some(&database));
    if names != before {
        let root = workspaces::store::dir_of(notes, &meta.workspace_id)?;
        let tx = conn.unchecked_transaction()?;
        for row in repository::siblings(&tx, &meta.workspace_id, Some(id))? {
            if let Ok(page) = store::read(&root, &row.id) {
                search::index_page(&tx, &meta.workspace_id, &page, &names)?;
            }
        }
        tx.commit()?;
    }
    get(conn, notes, id)
}

/// Merges `patch` into a row's values: its keys replace the stored ones, a JSON null removes
/// the key, every other key is left alone. Two cells edited in a row never undo each other.
pub fn patch_properties(
    conn: &Connection,
    notes: &Path,
    id: &str,
    patch: serde_json::Map<String, serde_json::Value>,
) -> AppResult<PageMeta> {
    if patch
        .values()
        .any(|v| v.to_string().len() > MAX_VALUE_BYTES)
    {
        return Err(AppError::InvalidInput(
            "a property value is too large".into(),
        ));
    }
    let current = meta_of(conn, id)?.properties;
    let added = patch
        .iter()
        .filter(|(k, v)| !v.is_null() && !current.contains_key(*k))
        .count();
    if current.len() + added > MAX_ROW_KEYS {
        return Err(AppError::InvalidInput(
            "the row has too many properties".into(),
        ));
    }
    mutate(conn, notes, id, |p| {
        for (key, value) in patch {
            if value.is_null() {
                p.properties.remove(&key);
            } else {
                p.properties.insert(key, value);
            }
        }
    })
}

/// An empty title is allowed; the UI shows "Untitled".
pub fn rename(conn: &Connection, notes: &Path, id: &str, title: &str) -> AppResult<PageMeta> {
    let title: String = title.trim().chars().take(MAX_TITLE_CHARS).collect();
    mutate(conn, notes, id, |p| p.title = title)
}

pub fn set_icon(
    conn: &Connection,
    notes: &Path,
    id: &str,
    icon: Option<&str>,
) -> AppResult<PageMeta> {
    mutate(conn, notes, id, |p| p.icon = icon.map(str::to_string))
}

pub fn save_content(
    conn: &Connection,
    notes: &Path,
    id: &str,
    content: serde_json::Value,
) -> AppResult<PageMeta> {
    if !content.is_array() {
        return Err(AppError::InvalidInput("content must be an array".into()));
    }
    // This replaces the whole text. If another Mac changed the page and the editor never
    // showed that, its version is kept as a conflict instead of vanishing under this save.
    let ws_id = match meta_of(conn, id) {
        Ok(meta) => meta.workspace_id,
        // Removed on another Mac while this text was still unsaved here: the page comes back
        // from its backup and takes the save. Typing is never dropped for a delete elsewhere.
        Err(AppError::NotFound(_)) => {
            let Some(ws_id) = tracker::with(|t| t.revive(id, now() as u64)).flatten() else {
                return Err(AppError::NotFound(format!("page {id}")));
            };
            reindex(conn, notes, &ws_id)?;
            ws_id
        }
        Err(e) => return Err(e),
    };
    tracker::with(|t| t.guard_overwrite(&ws_id, id, now() as u64)).transpose()?;
    mutate(conn, notes, id, |p| p.content = content)
}

/// Moves `id` under `parent_id` (None = top level), placed just before `before_id` (None = last).
/// A page stays in its workspace.
pub fn move_to(
    conn: &Connection,
    notes: &Path,
    id: &str,
    parent_id: Option<&str>,
    before_id: Option<&str>,
) -> AppResult<PageMeta> {
    // Every check runs before anything is written.
    let (ws_id, root) = locate(conn, notes, id)?;
    store::read(&root, id)?;
    require_parent(conn, &ws_id, parent_id)?;
    if let Some(pid) = parent_id
        && (pid == id || repository::ancestors(conn, pid)?.iter().any(|a| a == id))
    {
        return Err(AppError::InvalidInput(
            "a page cannot be moved into itself or its own subpage".into(),
        ));
    }
    // Under a database a page is one of its rows and leaves the tree. Reordering rows is fine.
    if let Some(pid) = parent_id
        && meta_of(conn, pid)?.kind == PageKind::Database
        && meta_of(conn, id)?.parent_id.as_deref() != Some(pid)
    {
        return Err(AppError::InvalidInput(
            "a page cannot be moved into a database".into(),
        ));
    }
    let mut siblings = repository::siblings(conn, &ws_id, parent_id)?;
    siblings.retain(|s| s.id != id);

    let position = match before_id {
        None => siblings.last().map_or(0.0, |s| s.position) + 1.0,
        Some(before) => {
            let Some(i) = siblings.iter().position(|s| s.id == before) else {
                return Err(AppError::InvalidInput(format!(
                    "page {before} is not a child of the target parent"
                )));
            };
            let next = siblings[i].position;
            let prev = if i == 0 {
                next - 1.0
            } else {
                siblings[i - 1].position
            };
            if next - prev >= MIN_GAP {
                (prev + next) / 2.0
            } else {
                // shortcut: renumbers every sibling file; fine below a few thousand siblings,
                // switch to a string-based order key if folders grow past that.
                // New slots sit above every current position and are written last sibling
                // first, so the order is right after each write, even if a later one fails.
                let base = siblings.last().map_or(0.0, |s| s.position).ceil();
                for (n, sibling) in siblings.iter().enumerate().rev() {
                    let mut page = store::read_for_update(&root, &sibling.id, now() as u64)?;
                    page.position = base + if n < i { n + 1 } else { n + 2 } as f64;
                    store::write(&root, &page)?;
                    repository::upsert(conn, &page.meta(&ws_id))?;
                }
                base + (i + 1) as f64
            }
        }
    };

    mutate(conn, notes, id, |p| {
        p.parent_id = parent_id.map(str::to_string);
        p.position = position;
    })
}

/// Rewrites one page file and its index row without touching `updated_at`: trash and restore
/// are not edits.
fn rewrite(
    conn: &Connection,
    root: &Path,
    ws_id: &str,
    id: &str,
    change: impl FnOnce(&mut Page),
) -> AppResult<()> {
    let mut page = store::read_for_update(root, id, now() as u64)?;
    change(&mut page);
    store::write(root, &page)?;
    repository::upsert(conn, &page.meta(ws_id))?;
    search::index_page(conn, ws_id, &page, &option_names_for(conn, root, &page))
}

/// Moves the page and everything below it to the trash. Returns the ids it moved; pages that
/// were already there keep their own time, so a later restore does not bring them back.
pub fn trash(conn: &Connection, notes: &Path, id: &str) -> AppResult<Vec<String>> {
    let (ws_id, root) = locate(conn, notes, id)?;
    if meta_of(conn, id)?.trashed_at.is_some() {
        return Ok(Vec::new());
    }
    let at = now();
    let mut moved: Vec<String> = Vec::new();
    for page in repository::subtree(conn, id)? {
        if page.trashed_at.is_some() {
            continue;
        }
        if let Err(e) = rewrite(conn, &root, &ws_id, &page.id, |p| p.trashed_at = Some(at)) {
            // All or nothing: a subtree half in the trash would come back only in part later.
            for done in &moved {
                let _ = rewrite(conn, &root, &ws_id, done, |p| p.trashed_at = None);
            }
            return Err(e);
        }
        moved.push(page.id);
    }
    Ok(moved)
}

/// Brings back the page and the pages that went to the trash with it. If its parent is still
/// in the trash (or gone), the page comes back at the top level, last.
pub fn restore(conn: &Connection, notes: &Path, id: &str) -> AppResult<Vec<String>> {
    let (ws_id, root) = locate(conn, notes, id)?;
    let meta = meta_of(conn, id)?;
    let Some(at) = meta.trashed_at else {
        return Ok(Vec::new());
    };
    let parent_alive = match &meta.parent_id {
        Some(pid) => repository::get_meta(conn, pid)?.is_some_and(|p| p.trashed_at.is_none()),
        None => true,
    };
    let top_position = repository::siblings(conn, &ws_id, None)?
        .last()
        .map_or(0.0, |s| s.position)
        + 1.0;

    let mut restored = Vec::new();
    for page in repository::subtree(conn, id)? {
        if page.trashed_at != Some(at) {
            continue;
        }
        let detach = page.id == id && !parent_alive;
        rewrite(conn, &root, &ws_id, &page.id, |p| {
            p.trashed_at = None;
            if detach {
                p.parent_id = None;
                p.position = top_position;
            }
        })?;
        restored.push(page.id);
    }
    Ok(restored)
}

pub fn list_trash(conn: &Connection, ws_id: &str) -> AppResult<Vec<PageMeta>> {
    repository::list_trash(conn, ws_id)
}

/// Replaces the page's tag ids as given; the caller decides which ids are valid. `touch` says
/// whether this counts as an edit of the page (the user tagging it) or not (a tag being deleted).
pub fn set_tags(
    conn: &Connection,
    notes: &Path,
    id: &str,
    tags: Vec<String>,
    touch: bool,
) -> AppResult<PageMeta> {
    if touch {
        return mutate(conn, notes, id, |p| p.tags = tags);
    }
    let (ws_id, root) = locate(conn, notes, id)?;
    rewrite(conn, &root, &ws_id, id, |p| p.tags = tags)?;
    meta_of(conn, id)
}

/// The cover is one of the page's own attachments, named by its stored file name.
pub fn set_cover(
    conn: &Connection,
    notes: &Path,
    id: &str,
    cover: Option<&str>,
) -> AppResult<PageMeta> {
    if let Some(file) = cover {
        attachment_path(conn, notes, id, file)?;
    }
    mutate(conn, notes, id, |p| p.cover = cover.map(str::to_string))
}

/// Stores an uploaded file for page `id` and returns the stored file name.
pub fn save_attachment(
    conn: &Connection,
    notes: &Path,
    id: &str,
    name: &str,
    bytes: &[u8],
) -> AppResult<String> {
    let (_, root) = locate(conn, notes, id)?;
    attachments::save(&root, id, name, bytes)
}

/// The absolute path of one of page `id`'s attachments (which may not exist on disk).
pub fn attachment_path(
    conn: &Connection,
    notes: &Path,
    id: &str,
    file: &str,
) -> AppResult<PathBuf> {
    let (_, root) = locate(conn, notes, id)?;
    attachments::path(&root, id, file)
}

/// Deletes everything in a workspace's trash for good (see `purge`). Returns the deleted ids.
/// Stops at the first failure: what was deleted stays deleted, the rest stays in the trash.
pub fn empty_trash(conn: &Connection, notes: &Path, ws_id: &str) -> AppResult<Vec<String>> {
    let mut deleted = Vec::new();
    for top in list_trash(conn, ws_id)? {
        // Trashed on its own before its parent was: already deleted along with the parent.
        if !deleted.contains(&top.id) {
            deleted.extend(purge(conn, notes, &top.id)?);
        }
    }
    Ok(deleted)
}

/// Deletes a trashed page and everything below it for good: page files, their attachment
/// folders, index rows. The only place notes are removed from disk. Returns the deleted ids.
pub fn purge(conn: &Connection, notes: &Path, id: &str) -> AppResult<Vec<String>> {
    let (_, root) = locate(conn, notes, id)?;
    if meta_of(conn, id)?.trashed_at.is_none() {
        return Err(AppError::InvalidInput(
            "only a page in the trash can be deleted for good".into(),
        ));
    }
    let mut doomed = repository::subtree(conn, id)?;
    // A page under it that is not in the trash (added on another Mac meanwhile) is a live note.
    doomed.retain(|p| p.trashed_at.is_some());
    // An image or file block copied to another page still points into this page's folder.
    // Such a folder stays: losing a little disk space beats breaking a page that remains.
    let survivors: Vec<String> = store::read_all(&root)?
        .into_iter()
        .filter(|p| !doomed.iter().any(|d| d.id == p.id))
        .map(|p| p.content.to_string())
        .collect();
    let mut deleted = Vec::new();
    for page in doomed {
        store::remove(&root, &page.id)?;
        let reference = format!("attachment://{}/", page.id);
        if survivors.iter().any(|content| content.contains(&reference)) {
            log::info!(
                "keeping the attachments of {}: another page uses them",
                page.id
            );
        } else if let Err(e) = attachments::remove_all(&root, &page.id) {
            // The page is already gone; a leftover attachment folder is only wasted space.
            log::warn!("could not remove the attachments of {}: {e}", page.id);
        }
        repository::delete(conn, &page.id)?;
        search::remove_page(conn, &page.workspace_id, &page.id)?;
        deleted.push(page.id);
    }
    Ok(deleted)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shared::db;
    use crate::shared::error::AppError;
    use rusqlite::Connection;
    use serde_json::json;
    use std::fs;
    use std::path::Path;

    use crate::domain::workspaces;

    /// A notes folder with one workspace, indexed.
    fn setup() -> (Connection, tempfile::TempDir) {
        let dir = tempfile::tempdir().unwrap();
        let conn = db::open_in_memory().unwrap();
        workspaces::store::init(dir.path(), "Personal").unwrap();
        workspaces::reindex_all(&conn, dir.path()).unwrap();
        (conn, dir)
    }

    /// Id of the first workspace.
    fn ws(notes: &Path) -> String {
        workspaces::store::read_all(notes).unwrap()[0].id.clone()
    }

    /// Folder of the first workspace.
    fn ws_dir(notes: &Path) -> std::path::PathBuf {
        workspaces::store::dir_of(notes, &ws(notes)).unwrap()
    }

    fn file(notes: &Path, id: &str) -> std::path::PathBuf {
        ws_dir(notes).join("pages").join(format!("{id}.json"))
    }

    /// Ids of the non-trashed children of `parent`, in list order.
    fn children(conn: &Connection, parent: Option<&str>) -> Vec<String> {
        let ws: String = conn
            .query_row(
                "SELECT id FROM workspaces ORDER BY position LIMIT 1",
                [],
                |r| r.get(0),
            )
            .unwrap();
        list(conn, &ws)
            .unwrap()
            .into_iter()
            .filter(|p| p.parent_id.as_deref() == parent)
            .map(|p| p.id)
            .collect()
    }

    #[test]
    fn create_appends_after_existing_siblings() {
        let (conn, dir) = setup();
        let a = create(&conn, dir.path(), &ws(dir.path()), None).unwrap();
        let b = create(&conn, dir.path(), &ws(dir.path()), None).unwrap();
        let child = create(&conn, dir.path(), &ws(dir.path()), Some(&a.id)).unwrap();

        assert!(model::is_valid_id(&a.id));
        assert_eq!((a.title.as_str(), &a.kind), ("", &PageKind::Page));
        assert_eq!(a.content, json!([]));
        assert!(b.position > a.position);
        assert_eq!(children(&conn, None), vec![a.id.clone(), b.id]);
        assert_eq!(children(&conn, Some(&a.id)), vec![child.id.clone()]);
        assert_eq!(get(&conn, dir.path(), &child.id).unwrap(), child);
    }

    #[test]
    fn create_under_unknown_parent_is_not_found() {
        let (conn, dir) = setup();
        let missing = "0b6f1a52-3c4d-4e5f-8a9b-0c1d2e3f4a5b";
        assert!(matches!(
            create(&conn, dir.path(), &ws(dir.path()), Some(missing)),
            Err(AppError::NotFound(_))
        ));
        assert_eq!(
            fs::read_dir(ws_dir(dir.path()).join("pages"))
                .unwrap()
                .count(),
            0
        );
    }

    #[test]
    fn rename_trims_and_updates_file_and_index() {
        let (conn, dir) = setup();
        let a = create(&conn, dir.path(), &ws(dir.path()), None).unwrap();

        let meta = rename(&conn, dir.path(), &a.id, "  Tips  ").unwrap();
        assert_eq!(meta.title, "Tips");
        assert!(meta.updated_at >= a.updated_at);
        assert_eq!(get(&conn, dir.path(), &a.id).unwrap().title, "Tips");
        assert_eq!(list(&conn, &ws(dir.path())).unwrap()[0].title, "Tips");

        let long = "가".repeat(600);
        let meta = rename(&conn, dir.path(), &a.id, &long).unwrap();
        assert_eq!(meta.title.chars().count(), 500);
    }

    #[test]
    fn set_icon_sets_and_clears() {
        let (conn, dir) = setup();
        let a = create(&conn, dir.path(), &ws(dir.path()), None).unwrap();
        let meta = set_icon(&conn, dir.path(), &a.id, Some("🍚")).unwrap();
        assert_eq!(meta.icon.as_deref(), Some("🍚"));
        assert_eq!(
            list(&conn, &ws(dir.path())).unwrap()[0].icon.as_deref(),
            Some("🍚")
        );
        set_icon(&conn, dir.path(), &a.id, None).unwrap();
        assert_eq!(get(&conn, dir.path(), &a.id).unwrap().icon, None);
    }

    #[test]
    fn save_content_rejects_non_array_and_keeps_old_content() {
        let (conn, dir) = setup();
        let a = create(&conn, dir.path(), &ws(dir.path()), None).unwrap();
        let blocks = json!([{ "type": "paragraph", "content": "hi" }]);
        save_content(&conn, dir.path(), &a.id, blocks.clone()).unwrap();

        let err = save_content(&conn, dir.path(), &a.id, json!({ "not": "array" }));
        assert!(matches!(err, Err(AppError::InvalidInput(_))));
        assert_eq!(get(&conn, dir.path(), &a.id).unwrap().content, blocks);
    }

    #[test]
    fn mutating_a_missing_page_is_not_found() {
        let (conn, dir) = setup();
        let missing = "0b6f1a52-3c4d-4e5f-8a9b-0c1d2e3f4a5b";
        assert!(matches!(
            rename(&conn, dir.path(), missing, "x"),
            Err(AppError::NotFound(_))
        ));
    }

    #[test]
    fn move_to_before_sibling_orders_between() {
        let (conn, dir) = setup();
        let a = create(&conn, dir.path(), &ws(dir.path()), None).unwrap().id;
        let b = create(&conn, dir.path(), &ws(dir.path()), None).unwrap().id;
        let c = create(&conn, dir.path(), &ws(dir.path()), None).unwrap().id;

        move_to(&conn, dir.path(), &c, None, Some(&b)).unwrap();
        assert_eq!(children(&conn, None), vec![a.clone(), c.clone(), b.clone()]);

        // Before the first sibling, then back to last, then into a parent.
        move_to(&conn, dir.path(), &b, None, Some(&a)).unwrap();
        assert_eq!(children(&conn, None), vec![b.clone(), a.clone(), c.clone()]);
        move_to(&conn, dir.path(), &b, None, None).unwrap();
        assert_eq!(children(&conn, None), vec![a.clone(), c.clone(), b.clone()]);
        let meta = move_to(&conn, dir.path(), &b, Some(&a), None).unwrap();
        assert_eq!(meta.parent_id.as_deref(), Some(a.as_str()));
        assert_eq!(
            get(&conn, dir.path(), &b).unwrap().parent_id,
            Some(a.clone())
        );
        assert_eq!(children(&conn, None), vec![a, c]);
    }

    #[test]
    fn move_before_a_page_that_is_not_a_sibling_is_rejected() {
        let (conn, dir) = setup();
        let a = create(&conn, dir.path(), &ws(dir.path()), None).unwrap().id;
        let child = create(&conn, dir.path(), &ws(dir.path()), Some(&a))
            .unwrap()
            .id;
        let b = create(&conn, dir.path(), &ws(dir.path()), None).unwrap().id;
        assert!(matches!(
            move_to(&conn, dir.path(), &b, None, Some(&child)),
            Err(AppError::InvalidInput(_))
        ));
    }

    #[test]
    fn move_into_own_descendant_is_rejected() {
        let (conn, dir) = setup();
        let a = create(&conn, dir.path(), &ws(dir.path()), None).unwrap().id;
        let b = create(&conn, dir.path(), &ws(dir.path()), Some(&a))
            .unwrap()
            .id;
        let c = create(&conn, dir.path(), &ws(dir.path()), Some(&b))
            .unwrap()
            .id;
        let before = fs::read(file(dir.path(), &a)).unwrap();

        for target in [&a, &b, &c] {
            assert!(matches!(
                move_to(&conn, dir.path(), &a, Some(target), None),
                Err(AppError::InvalidInput(_))
            ));
        }
        assert_eq!(fs::read(file(dir.path(), &a)).unwrap(), before);
        assert_eq!(children(&conn, None), vec![a]);
    }

    #[test]
    fn positions_are_renumbered_when_the_gap_runs_out() {
        let (conn, dir) = setup();
        let a = create(&conn, dir.path(), &ws(dir.path()), None).unwrap().id;
        let b = create(&conn, dir.path(), &ws(dir.path()), None).unwrap().id;
        let mut expected = vec![a];
        for _ in 0..60 {
            let n = create(&conn, dir.path(), &ws(dir.path()), None).unwrap().id;
            move_to(&conn, dir.path(), &n, None, Some(&b)).unwrap();
            expected.push(n);
        }
        expected.push(b);

        assert_eq!(children(&conn, None), expected);
        // The files agree with the index after a rebuild.
        reindex(&conn, dir.path(), &ws(dir.path())).unwrap();
        assert_eq!(children(&conn, None), expected);
        let positions: Vec<f64> = list(&conn, &ws(dir.path()))
            .unwrap()
            .iter()
            .map(|p| p.position)
            .collect();
        assert!(positions.windows(2).all(|w| w[1] - w[0] >= 1e-6));
    }

    #[test]
    fn reindex_rebuilds_an_empty_index_from_files() {
        let (conn, dir) = setup();
        let a = create(&conn, dir.path(), &ws(dir.path()), None).unwrap();
        let b = create(&conn, dir.path(), &ws(dir.path()), Some(&a.id)).unwrap();
        rename(&conn, dir.path(), &b.id, "Child").unwrap();
        let expected = list(&conn, &ws(dir.path())).unwrap();

        let fresh = db::open_in_memory().unwrap();
        workspaces::reindex_all(&fresh, dir.path()).unwrap();
        assert_eq!(list(&fresh, &ws(dir.path())).unwrap(), expected);
    }

    #[test]
    fn reindex_drops_rows_whose_file_is_gone() {
        let (conn, dir) = setup();
        let a = create(&conn, dir.path(), &ws(dir.path()), None).unwrap();
        let b = create(&conn, dir.path(), &ws(dir.path()), None).unwrap();
        fs::remove_file(file(dir.path(), &a.id)).unwrap();

        assert_eq!(reindex(&conn, dir.path(), &ws(dir.path())).unwrap(), 1);
        assert_eq!(children(&conn, None), vec![b.id]);
    }

    #[test]
    fn reindex_skips_corrupt_and_tmp_files_and_keeps_them() {
        let (conn, dir) = setup();
        let good = create(&conn, dir.path(), &ws(dir.path()), None).unwrap();
        let pages = ws_dir(dir.path()).join("pages");
        let corrupt = pages.join("0b6f1a52-3c4d-4e5f-8a9b-0c1d2e3f4a5b.json");
        let tmp = pages.join("1b6f1a52-3c4d-4e5f-8a9b-0c1d2e3f4a5b.json.tmp");
        let other = pages.join("notes.txt");
        fs::write(&corrupt, "{\"id\":").unwrap();
        fs::write(&tmp, "{\"id\":").unwrap();
        fs::write(&other, "hello").unwrap();

        assert_eq!(reindex(&conn, dir.path(), &ws(dir.path())).unwrap(), 1);
        assert_eq!(children(&conn, None), vec![good.id.clone()]);
        for path in [&corrupt, &tmp, &other, &file(dir.path(), &good.id)] {
            assert!(path.exists(), "{path:?} was removed");
        }
        assert_eq!(fs::read(&corrupt).unwrap(), b"{\"id\":");
    }

    #[test]
    fn reindex_keeps_the_row_of_a_page_whose_file_does_not_parse() {
        let (conn, dir) = setup();
        let page = create(&conn, dir.path(), &ws(dir.path()), None).unwrap();
        // Half-synced by iCloud: the page is still there, just not readable right now.
        fs::write(file(dir.path(), &page.id), "{\"id\":").unwrap();

        reindex(&conn, dir.path(), &ws(dir.path())).unwrap();

        assert_eq!(children(&conn, None), vec![page.id]);
    }

    fn imported(id: &str, parent: Option<&str>, title: &str) -> Imported {
        Imported {
            id: id.into(),
            parent_id: parent.map(str::to_owned),
            title: title.into(),
            icon: None,
            kind: PageKind::Page,
            created_at: 1,
            updated_at: 2,
            cover: None,
            database: None,
            properties: serde_json::Map::new(),
            content: serde_json::json!([]),
            extra: serde_json::Map::new(),
        }
    }

    #[test]
    fn import_creates_last_among_siblings() {
        let (conn, dir) = setup();
        let first = create(&conn, dir.path(), &ws(dir.path()), None).unwrap();
        let id = "0b6f1a52-3c4d-4e5f-8a9b-0c1d2e3f4a5b";

        let meta = import(
            &conn,
            dir.path(),
            &ws(dir.path()),
            imported(id, None, "From Notion"),
        )
        .unwrap();

        assert_eq!(children(&conn, None), vec![first.id, id.to_owned()]);
        assert_eq!((meta.created_at, meta.updated_at), (1, 2));
        assert_eq!(get(&conn, dir.path(), id).unwrap().title, "From Notion");
    }

    #[test]
    fn import_replaces_an_existing_page_and_keeps_its_position() {
        let (conn, dir) = setup();
        let id = "0b6f1a52-3c4d-4e5f-8a9b-0c1d2e3f4a5b";
        import(
            &conn,
            dir.path(),
            &ws(dir.path()),
            imported(id, None, "Old"),
        )
        .unwrap();
        let after = create(&conn, dir.path(), &ws(dir.path()), None).unwrap();

        import(
            &conn,
            dir.path(),
            &ws(dir.path()),
            imported(id, None, "New"),
        )
        .unwrap();

        assert_eq!(children(&conn, None), vec![id.to_owned(), after.id]);
        assert_eq!(get(&conn, dir.path(), id).unwrap().title, "New");
        // A parent that is not a page of this workspace is refused, and nothing is written.
        let orphan = imported(
            "11111111-2222-4333-8444-555555555555",
            Some("22222222-2222-4333-8444-555555555555"),
            "x",
        );
        assert!(import(&conn, dir.path(), &ws(dir.path()), orphan).is_err());
        assert!(!file(dir.path(), "11111111-2222-4333-8444-555555555555").exists());
    }

    #[test]
    fn list_excludes_trashed_pages() {
        let (conn, dir) = setup();
        let a = create(&conn, dir.path(), &ws(dir.path()), None).unwrap();
        let b = create(&conn, dir.path(), &ws(dir.path()), None).unwrap();
        let mut trashed = get(&conn, dir.path(), &a.id).unwrap();
        trashed.trashed_at = Some(1);
        store::write(&ws_dir(dir.path()), &trashed).unwrap();

        reindex(&conn, dir.path(), &ws(dir.path())).unwrap();
        assert_eq!(children(&conn, None), vec![b.id]);
    }

    /// Three top-level pages 1e-7 apart, so inserting between the last two must renumber.
    fn crowded(conn: &Connection, root: &Path) -> Vec<String> {
        let mut ids = Vec::new();
        for n in 0..3 {
            let mut page = create(conn, root, &ws(root), None).unwrap();
            page.position = 1.0 + n as f64 * 1e-7;
            store::write(&ws_dir(root), &page).unwrap();
            ids.push(page.id);
        }
        reindex(conn, root, &ws(root)).unwrap();
        ids
    }

    #[test]
    fn a_failed_renumber_keeps_the_sibling_order() {
        // Whichever sibling file cannot be read, the pages that remain keep their order.
        for broken in 0..3 {
            let (conn, dir) = setup();
            let ids = crowded(&conn, dir.path());
            let x = create(&conn, dir.path(), &ws(dir.path()), None).unwrap().id;
            fs::remove_file(file(dir.path(), &ids[broken])).unwrap();

            assert!(move_to(&conn, dir.path(), &x, None, Some(&ids[2])).is_err());
            let order: Vec<String> = children(&conn, None)
                .into_iter()
                .filter(|id| *id != x)
                .collect();
            assert_eq!(order, ids, "sibling {broken} unreadable");
        }
    }

    #[test]
    fn renumbering_places_the_moved_page_before_its_target() {
        let (conn, dir) = setup();
        let ids = crowded(&conn, dir.path());
        let x = create(&conn, dir.path(), &ws(dir.path()), None).unwrap().id;

        move_to(&conn, dir.path(), &x, None, Some(&ids[2])).unwrap();
        let expected = vec![ids[0].clone(), ids[1].clone(), x, ids[2].clone()];
        assert_eq!(children(&conn, None), expected);
    }

    #[test]
    fn a_page_of_an_unknown_kind_is_listed_and_keeps_its_kind() {
        let (conn, dir) = setup();
        let a = create(&conn, dir.path(), &ws(dir.path()), None).unwrap();
        let path = file(dir.path(), &a.id);
        let raw = fs::read_to_string(&path).unwrap();
        fs::write(
            &path,
            raw.replace("\"kind\": \"page\"", "\"kind\": \"whiteboard\""),
        )
        .unwrap();

        assert_eq!(reindex(&conn, dir.path(), &ws(dir.path())).unwrap(), 1);
        assert_eq!(children(&conn, None), vec![a.id.clone()]);
        rename(&conn, dir.path(), &a.id, "Board").unwrap();
        assert!(
            fs::read_to_string(&path)
                .unwrap()
                .contains("\"kind\": \"whiteboard\"")
        );
    }

    #[test]
    fn a_page_can_be_moved_next_to_an_orphan_shown_at_the_top_level() {
        let (conn, dir) = setup();
        let a = create(&conn, dir.path(), &ws(dir.path()), None).unwrap().id;
        let mut orphan = create(&conn, dir.path(), &ws(dir.path()), None).unwrap();
        orphan.parent_id = Some("0b6f1a52-3c4d-4e5f-8a9b-0c1d2e3f4a5b".into());
        store::write(&ws_dir(dir.path()), &orphan).unwrap();
        reindex(&conn, dir.path(), &ws(dir.path())).unwrap();
        let b = create(&conn, dir.path(), &ws(dir.path()), None).unwrap();
        assert!(b.position > orphan.position);

        move_to(&conn, dir.path(), &b.id, None, Some(&orphan.id)).unwrap();
        let top: Vec<String> = repository::siblings(&conn, &ws(dir.path()), None)
            .unwrap()
            .into_iter()
            .map(|p| p.id)
            .collect();
        assert_eq!(top, vec![a, b.id, orphan.id]);
    }

    /// A second workspace next to the default one.
    fn second(conn: &Connection, notes: &Path) -> String {
        workspaces::create(conn, notes, "Work").unwrap().id
    }

    #[test]
    fn pages_are_listed_per_workspace() {
        let (conn, dir) = setup();
        let other = second(&conn, dir.path());
        let a = create(&conn, dir.path(), &ws(dir.path()), None).unwrap();
        let b = create(&conn, dir.path(), &other, None).unwrap();

        let ids = |w: &str| -> Vec<String> {
            list(&conn, w).unwrap().into_iter().map(|p| p.id).collect()
        };
        assert_eq!(ids(&ws(dir.path())), vec![a.id.clone()]);
        assert_eq!(ids(&other), vec![b.id.clone()]);
        assert_eq!(list(&conn, &other).unwrap()[0].workspace_id, other);
        assert!(
            workspaces::store::dir_of(dir.path(), &other)
                .unwrap()
                .join(format!("pages/{}.json", b.id))
                .exists()
        );
    }

    #[test]
    fn create_under_a_parent_from_another_workspace_is_rejected() {
        let (conn, dir) = setup();
        let other = second(&conn, dir.path());
        let a = create(&conn, dir.path(), &ws(dir.path()), None).unwrap();
        assert!(matches!(
            create(&conn, dir.path(), &other, Some(&a.id)),
            Err(AppError::InvalidInput(_))
        ));
        assert!(list(&conn, &other).unwrap().is_empty());
    }

    #[test]
    fn move_to_a_parent_in_another_workspace_is_rejected() {
        let (conn, dir) = setup();
        let other = second(&conn, dir.path());
        let a = create(&conn, dir.path(), &ws(dir.path()), None).unwrap().id;
        let b = create(&conn, dir.path(), &other, None).unwrap().id;
        let before = fs::read(file(dir.path(), &a)).unwrap();

        assert!(matches!(
            move_to(&conn, dir.path(), &a, Some(&b), None),
            Err(AppError::InvalidInput(_))
        ));
        assert_eq!(fs::read(file(dir.path(), &a)).unwrap(), before);
    }

    #[test]
    fn get_finds_the_page_without_being_told_its_workspace() {
        let (conn, dir) = setup();
        let other = second(&conn, dir.path());
        let b = create(&conn, dir.path(), &other, None).unwrap();
        assert_eq!(get(&conn, dir.path(), &b.id).unwrap(), b);
        rename(&conn, dir.path(), &b.id, "In work").unwrap();
        assert_eq!(get(&conn, dir.path(), &b.id).unwrap().title, "In work");
    }

    #[test]
    fn trash_hides_the_page_and_its_descendants_from_the_tree() {
        let (conn, dir) = setup();
        let w = ws(dir.path());
        let a = create(&conn, dir.path(), &w, None).unwrap().id;
        let b = create(&conn, dir.path(), &w, Some(&a)).unwrap().id;
        let c = create(&conn, dir.path(), &w, Some(&b)).unwrap().id;
        let other = create(&conn, dir.path(), &w, None).unwrap().id;

        let mut ids = trash(&conn, dir.path(), &a).unwrap();
        ids.sort();
        let mut expected = vec![a.clone(), b.clone(), c.clone()];
        expected.sort();
        assert_eq!(ids, expected);
        assert_eq!(children(&conn, None), vec![other]);
        assert!(get(&conn, dir.path(), &c).unwrap().trashed_at.is_some());
        // The file is still there: the trash is not a delete.
        assert!(file(dir.path(), &a).exists());
    }

    #[test]
    fn restore_brings_back_the_subtree_trashed_together_but_not_an_earlier_trashed_child() {
        let (conn, dir) = setup();
        let w = ws(dir.path());
        let a = create(&conn, dir.path(), &w, None).unwrap().id;
        let b = create(&conn, dir.path(), &w, Some(&a)).unwrap().id;
        let early = create(&conn, dir.path(), &w, Some(&a)).unwrap().id;
        trash(&conn, dir.path(), &early).unwrap();
        std::thread::sleep(std::time::Duration::from_millis(3));
        trash(&conn, dir.path(), &a).unwrap();

        let mut ids = restore(&conn, dir.path(), &a).unwrap();
        ids.sort();
        let mut expected = vec![a.clone(), b.clone()];
        expected.sort();
        assert_eq!(ids, expected);
        assert_eq!(children(&conn, Some(&a)), vec![b]);
        assert!(get(&conn, dir.path(), &early).unwrap().trashed_at.is_some());
        let in_trash: Vec<String> = list_trash(&conn, &w)
            .unwrap()
            .into_iter()
            .map(|p| p.id)
            .collect();
        assert_eq!(in_trash, vec![early]);
    }

    #[test]
    fn restore_under_a_trashed_parent_moves_the_page_to_the_top_level() {
        let (conn, dir) = setup();
        let w = ws(dir.path());
        let a = create(&conn, dir.path(), &w, None).unwrap().id;
        let b = create(&conn, dir.path(), &w, Some(&a)).unwrap().id;
        trash(&conn, dir.path(), &a).unwrap();

        restore(&conn, dir.path(), &b).unwrap();
        assert_eq!(children(&conn, None), vec![b.clone()]);
        assert_eq!(get(&conn, dir.path(), &b).unwrap().parent_id, None);
        assert!(get(&conn, dir.path(), &a).unwrap().trashed_at.is_some());
    }

    #[test]
    fn list_trash_shows_only_subtree_roots() {
        let (conn, dir) = setup();
        let w = ws(dir.path());
        let a = create(&conn, dir.path(), &w, None).unwrap().id;
        create(&conn, dir.path(), &w, Some(&a)).unwrap();
        let other = create(&conn, dir.path(), &w, None).unwrap().id;
        trash(&conn, dir.path(), &a).unwrap();
        std::thread::sleep(std::time::Duration::from_millis(3));
        trash(&conn, dir.path(), &other).unwrap();

        let ids: Vec<String> = list_trash(&conn, &w)
            .unwrap()
            .into_iter()
            .map(|p| p.id)
            .collect();
        assert_eq!(ids, vec![other, a]);
    }

    #[test]
    fn restoring_or_trashing_twice_changes_nothing() {
        let (conn, dir) = setup();
        let a = create(&conn, dir.path(), &ws(dir.path()), None).unwrap().id;
        assert!(restore(&conn, dir.path(), &a).unwrap().is_empty());
        trash(&conn, dir.path(), &a).unwrap();
        let at = get(&conn, dir.path(), &a).unwrap().trashed_at;
        assert!(trash(&conn, dir.path(), &a).unwrap().is_empty());
        assert_eq!(get(&conn, dir.path(), &a).unwrap().trashed_at, at);
    }

    #[test]
    fn empty_trash_deletes_everything_in_the_trash_of_that_workspace_only() {
        let (conn, dir) = setup();
        let ws = ws(dir.path());
        let kept = create(&conn, dir.path(), &ws, None).unwrap();
        let a = create(&conn, dir.path(), &ws, None).unwrap();
        let a_child = create(&conn, dir.path(), &ws, Some(&a.id)).unwrap();
        let b = create(&conn, dir.path(), &ws, None).unwrap();
        trash(&conn, dir.path(), &a.id).unwrap();
        trash(&conn, dir.path(), &b.id).unwrap();
        let other = workspaces::create(&conn, dir.path(), "Other").unwrap();
        let elsewhere = create(&conn, dir.path(), &other.id, None).unwrap();
        trash(&conn, dir.path(), &elsewhere.id).unwrap();

        let mut deleted = empty_trash(&conn, dir.path(), &ws).unwrap();
        deleted.sort();

        let mut expected = vec![a.id.clone(), a_child.id.clone(), b.id.clone()];
        expected.sort();
        assert_eq!(deleted, expected);
        assert!(list_trash(&conn, &ws).unwrap().is_empty());
        assert!(!file(dir.path(), &a_child.id).exists());
        assert_eq!(children(&conn, None), vec![kept.id]);
        // Another workspace's trash is not touched.
        assert_eq!(list_trash(&conn, &other.id).unwrap().len(), 1);
        // An empty trash is fine.
        assert!(empty_trash(&conn, dir.path(), &ws).unwrap().is_empty());
    }

    #[test]
    fn purge_requires_the_page_to_be_in_the_trash() {
        let (conn, dir) = setup();
        let a = create(&conn, dir.path(), &ws(dir.path()), None).unwrap().id;
        assert!(matches!(
            purge(&conn, dir.path(), &a),
            Err(AppError::InvalidInput(_))
        ));
        assert!(file(dir.path(), &a).exists());
    }

    #[test]
    fn purge_removes_files_and_survives_a_missing_attachment_folder() {
        let (conn, dir) = setup();
        let w = ws(dir.path());
        let a = create(&conn, dir.path(), &w, None).unwrap().id;
        let b = create(&conn, dir.path(), &w, Some(&a)).unwrap().id;
        let keep = create(&conn, dir.path(), &w, None).unwrap().id;
        // `a` has attachments, `b` has none: its folder does not exist.
        let att = ws_dir(dir.path()).join("attachments").join(&a);
        fs::create_dir_all(&att).unwrap();
        fs::write(att.join("x.png"), b"png").unwrap();
        trash(&conn, dir.path(), &a).unwrap();

        let mut ids = purge(&conn, dir.path(), &a).unwrap();
        ids.sort();
        let mut expected = vec![a.clone(), b.clone()];
        expected.sort();
        assert_eq!(ids, expected);
        assert!(!file(dir.path(), &a).exists());
        assert!(!file(dir.path(), &b).exists());
        assert!(!att.exists());
        assert!(list_trash(&conn, &w).unwrap().is_empty());
        assert!(matches!(
            get(&conn, dir.path(), &a),
            Err(AppError::NotFound(_))
        ));
        assert!(file(dir.path(), &keep).exists());
    }

    #[test]
    fn set_cover_sets_and_clears_and_survives_a_rewrite() {
        let (conn, dir) = setup();
        let a = create(&conn, dir.path(), &ws(dir.path()), None).unwrap().id;
        let file = save_attachment(&conn, dir.path(), &a, "cover.jpg", b"jpg").unwrap();

        let meta = set_cover(&conn, dir.path(), &a, Some(&file)).unwrap();
        assert_eq!(meta.cover.as_deref(), Some(file.as_str()));
        rename(&conn, dir.path(), &a, "Titled").unwrap();
        assert_eq!(
            get(&conn, dir.path(), &a).unwrap().cover.as_deref(),
            Some(file.as_str())
        );
        assert_eq!(
            list(&conn, &ws(dir.path())).unwrap()[0].cover.as_deref(),
            Some(file.as_str())
        );

        // Only a stored attachment name is accepted: the value ends up in a file path.
        assert!(matches!(
            set_cover(&conn, dir.path(), &a, Some("../x.png")),
            Err(AppError::InvalidInput(_))
        ));
        assert_eq!(set_cover(&conn, dir.path(), &a, None).unwrap().cover, None);
    }

    #[test]
    fn purge_keeps_attachments_another_page_still_shows() {
        let (conn, dir) = setup();
        let w = ws(dir.path());
        let a = create(&conn, dir.path(), &w, None).unwrap().id;
        let b = create(&conn, dir.path(), &w, None).unwrap().id;
        let file = save_attachment(&conn, dir.path(), &a, "shot.png", b"png").unwrap();
        // The image block was copied from `a` into `b`: `b` points into `a`'s folder.
        let block =
            json!([{ "type": "image", "props": { "url": format!("attachment://{a}/{file}") } }]);
        save_content(&conn, dir.path(), &b, block).unwrap();
        trash(&conn, dir.path(), &a).unwrap();

        purge(&conn, dir.path(), &a).unwrap();

        assert!(!file_exists(dir.path(), &a));
        assert!(attachment_path(&conn, dir.path(), &b, &file).is_ok());
        assert!(
            ws_dir(dir.path())
                .join("attachments")
                .join(&a)
                .join(&file)
                .exists()
        );
    }

    fn file_exists(notes: &Path, id: &str) -> bool {
        file(notes, id).exists()
    }

    #[test]
    fn a_trashed_page_cannot_become_a_parent() {
        let (conn, dir) = setup();
        let w = ws(dir.path());
        let gone = create(&conn, dir.path(), &w, None).unwrap().id;
        let other = create(&conn, dir.path(), &w, None).unwrap().id;
        trash(&conn, dir.path(), &gone).unwrap();

        assert!(matches!(
            create(&conn, dir.path(), &w, Some(&gone)),
            Err(AppError::InvalidInput(_))
        ));
        assert!(matches!(
            move_to(&conn, dir.path(), &other, Some(&gone), None),
            Err(AppError::InvalidInput(_))
        ));
        assert_eq!(get(&conn, dir.path(), &other).unwrap().parent_id, None);
    }

    #[test]
    fn a_trash_that_fails_part_way_leaves_nothing_in_the_trash() {
        let (conn, dir) = setup();
        let w = ws(dir.path());
        let a = create(&conn, dir.path(), &w, None).unwrap().id;
        let b = create(&conn, dir.path(), &w, Some(&a)).unwrap().id;
        let c = create(&conn, dir.path(), &w, Some(&a)).unwrap().id;
        let d = create(&conn, dir.path(), &w, Some(&b)).unwrap().id;
        // One page of the subtree cannot be read.
        let saved = fs::read(file(dir.path(), &c)).unwrap();
        fs::remove_file(file(dir.path(), &c)).unwrap();

        assert!(trash(&conn, dir.path(), &a).is_err());
        for id in [&a, &b, &d] {
            assert_eq!(get(&conn, dir.path(), id).unwrap().trashed_at, None, "{id}");
        }
        assert!(list_trash(&conn, &w).unwrap().is_empty());

        // Once the file is back, the whole subtree goes and comes back together.
        fs::write(file(dir.path(), &c), saved).unwrap();
        assert_eq!(trash(&conn, dir.path(), &a).unwrap().len(), 4);
        assert_eq!(restore(&conn, dir.path(), &a).unwrap().len(), 4);
    }

    fn def() -> serde_json::Value {
        json!({
            "properties": [
                { "id": "title", "name": "Name", "type": "title" },
                { "id": "p1", "name": "Status", "type": "select", "options": [{ "id": "o1", "name": "Todo", "color": "gray" }] },
                { "id": "p2", "name": "Sum", "type": "formula", "expr": "1+1" }
            ],
            "views": [{ "id": "v1", "name": "Table", "type": "table", "visible": ["title", "p1"], "filters": [], "sorts": [], "future": true }],
            "schemaNote": "kept"
        })
    }

    fn patch(pairs: serde_json::Value) -> serde_json::Map<String, serde_json::Value> {
        pairs.as_object().unwrap().clone()
    }

    #[test]
    fn create_database_makes_a_database_page_with_its_definition() {
        let (conn, dir) = setup();
        let w = ws(dir.path());
        let db = create_database(&conn, dir.path(), &w, None, def()).unwrap();
        assert_eq!(db.kind, PageKind::Database);
        assert_eq!(db.database, Some(def()));
        assert_eq!(get(&conn, dir.path(), &db.id).unwrap(), db);
        assert_eq!(list(&conn, &w).unwrap()[0].kind, PageKind::Database);
        // Rows are ordinary child pages.
        let row = create(&conn, dir.path(), &w, Some(&db.id)).unwrap();
        assert_eq!(row.kind, PageKind::Page);
    }

    #[test]
    fn set_database_replaces_the_definition_and_rejects_plain_pages_and_bad_shapes() {
        let (conn, dir) = setup();
        let w = ws(dir.path());
        let db = create_database(&conn, dir.path(), &w, None, def())
            .unwrap()
            .id;
        let plain = create(&conn, dir.path(), &w, None).unwrap().id;

        let mut next = def();
        next["views"][0]["name"] = json!("Renamed");
        assert_eq!(
            set_database(&conn, dir.path(), &db, next.clone())
                .unwrap()
                .database,
            Some(next.clone())
        );
        assert!(matches!(
            set_database(&conn, dir.path(), &plain, def()),
            Err(AppError::InvalidInput(_))
        ));
        for bad in [
            json!([]),
            json!("x"),
            json!({}),
            json!({ "properties": [], "views": "x" }),
            json!({ "properties": [{ "name": "no id" }], "views": [] }),
            json!({ "properties": [1], "views": [] }),
            json!({ "properties": [], "views": [{ "id": 5 }] }),
        ] {
            assert!(
                matches!(
                    set_database(&conn, dir.path(), &db, bad.clone()),
                    Err(AppError::InvalidInput(_))
                ),
                "{bad}"
            );
            assert!(matches!(
                create_database(&conn, dir.path(), &w, None, bad),
                Err(AppError::InvalidInput(_))
            ));
        }
        assert_eq!(get(&conn, dir.path(), &db).unwrap().database, Some(next));
    }

    #[test]
    fn unknown_fields_inside_the_definition_survive() {
        let (conn, dir) = setup();
        let db = create_database(&conn, dir.path(), &ws(dir.path()), None, def())
            .unwrap()
            .id;
        rename(&conn, dir.path(), &db, "Tasks").unwrap();
        let raw = fs::read_to_string(file(dir.path(), &db)).unwrap();
        for kept in ["formula", "1+1", "\"future\": true", "schemaNote"] {
            assert!(raw.contains(kept), "{kept} missing");
        }
    }

    #[test]
    fn patch_properties_merges_and_null_removes() {
        let (conn, dir) = setup();
        let w = ws(dir.path());
        let db = create_database(&conn, dir.path(), &w, None, def())
            .unwrap()
            .id;
        let row = create(&conn, dir.path(), &w, Some(&db)).unwrap().id;

        patch_properties(&conn, dir.path(), &row, patch(json!({ "p1": "o1" }))).unwrap();
        // A second edit of another cell must not undo the first.
        let meta = patch_properties(
            &conn,
            dir.path(),
            &row,
            patch(json!({ "done": true, "when": { "start": "2026-12-01" } })),
        )
        .unwrap();
        assert_eq!(
            serde_json::Value::Object(meta.properties.clone()),
            json!({ "p1": "o1", "done": true, "when": { "start": "2026-12-01" } })
        );

        let meta = patch_properties(
            &conn,
            dir.path(),
            &row,
            patch(json!({ "p1": null, "done": false })),
        )
        .unwrap();
        assert_eq!(
            serde_json::Value::Object(meta.properties),
            json!({ "done": false, "when": { "start": "2026-12-01" } })
        );
        assert!(
            !fs::read_to_string(file(dir.path(), &row))
                .unwrap()
                .contains("\"p1\"")
        );
    }

    #[test]
    fn properties_reach_the_index_and_survive_reindex() {
        let (conn, dir) = setup();
        let w = ws(dir.path());
        let db = create_database(&conn, dir.path(), &w, None, def())
            .unwrap()
            .id;
        let row = create(&conn, dir.path(), &w, Some(&db)).unwrap().id;
        patch_properties(
            &conn,
            dir.path(),
            &row,
            patch(json!({ "p1": "o1", "tags2": ["a", "b"] })),
        )
        .unwrap();

        let find = |c: &Connection| {
            list(c, &w)
                .unwrap()
                .into_iter()
                .find(|p| p.id == row)
                .unwrap()
                .properties
        };
        let expected = patch(json!({ "p1": "o1", "tags2": ["a", "b"] }));
        assert_eq!(find(&conn), expected);
        let fresh = db::open_in_memory().unwrap();
        workspaces::reindex_all(&fresh, dir.path()).unwrap();
        assert_eq!(find(&fresh), expected);
        // A page without values has an empty map, not an error.
        assert!(
            list(&conn, &w)
                .unwrap()
                .into_iter()
                .find(|p| p.id == db)
                .unwrap()
                .properties
                .is_empty()
        );
    }

    #[test]
    fn oversized_definitions_and_values_are_rejected() {
        let (conn, dir) = setup();
        let w = ws(dir.path());
        let db = create_database(&conn, dir.path(), &w, None, def())
            .unwrap()
            .id;
        let row = create(&conn, dir.path(), &w, Some(&db)).unwrap().id;

        let many: Vec<serde_json::Value> =
            (0..201).map(|i| json!({ "id": format!("p{i}") })).collect();
        assert!(matches!(
            set_database(
                &conn,
                dir.path(),
                &db,
                json!({ "properties": many, "views": [] })
            ),
            Err(AppError::InvalidInput(_))
        ));
        let huge =
            json!({ "properties": [{ "id": "a", "name": "x".repeat(300_000) }], "views": [] });
        assert!(matches!(
            set_database(&conn, dir.path(), &db, huge),
            Err(AppError::InvalidInput(_))
        ));
        assert!(matches!(
            patch_properties(
                &conn,
                dir.path(),
                &row,
                patch(json!({ "p1": "x".repeat(20_000) }))
            ),
            Err(AppError::InvalidInput(_))
        ));
        let mut wide = serde_json::Map::new();
        for i in 0..201 {
            wide.insert(format!("k{i}"), json!(1));
        }
        assert!(matches!(
            patch_properties(&conn, dir.path(), &row, wide),
            Err(AppError::InvalidInput(_))
        ));
        assert!(get(&conn, dir.path(), &row).unwrap().properties.is_empty());
    }

    #[test]
    fn a_row_is_found_by_a_property_value() {
        let (conn, dir) = setup();
        let w = ws(dir.path());
        let db = create_database(&conn, dir.path(), &w, None, def())
            .unwrap()
            .id;
        let row = create(&conn, dir.path(), &w, Some(&db)).unwrap().id;
        patch_properties(
            &conn,
            dir.path(),
            &row,
            patch(json!({ "note": "quarterly budget", "links": ["https://example.org/spec"] })),
        )
        .unwrap();

        let ids = |q: &str| -> Vec<String> {
            crate::domain::search::search(&conn, &w, q, &[])
                .unwrap()
                .into_iter()
                .map(|h| h.page.id)
                .collect()
        };
        assert_eq!(ids("budget"), vec![row.clone()]);
        assert_eq!(ids("example.org"), vec![row]);
    }

    #[test]
    fn a_row_is_found_by_the_names_of_its_tags_and_follows_a_rename() {
        let (conn, dir) = setup();
        let w = ws(dir.path());
        let with_tags = |rust: &str| {
            json!({ "properties": [{ "id": "title", "name": "Name", "type": "title" },
                { "id": "tags", "name": "Tags", "type": "multiSelect", "options": [
                    { "id": "o-rust", "name": rust, "color": "blue" }, { "id": "o-tips", "name": "tips", "color": "green" }] },
                { "id": "state", "name": "State", "type": "select", "options": [{ "id": "o-done", "name": "finished", "color": "gray" }] }],
                "views": [] })
        };
        let db = create_database(&conn, dir.path(), &w, None, with_tags("rustacean"))
            .unwrap()
            .id;
        let row = create(&conn, dir.path(), &w, Some(&db)).unwrap().id;
        patch_properties(
            &conn,
            dir.path(),
            &row,
            patch(json!({ "tags": ["o-rust"], "state": "o-done" })),
        )
        .unwrap();

        let ids = |q: &str| -> Vec<String> {
            crate::domain::search::search(&conn, &w, q, &[])
                .unwrap()
                .into_iter()
                .map(|h| h.page.id)
                .collect()
        };
        assert_eq!(ids("rustacean"), vec![row.clone()]);
        assert_eq!(ids("finished"), vec![row.clone()]);
        // An option the row does not have does not find it; nor do the option ids.
        assert!(ids("tips").is_empty());
        assert!(ids("o-rust").is_empty());

        // Renaming the tag in the database re-indexes its rows.
        set_database(&conn, dir.path(), &db, with_tags("ferris")).unwrap();
        assert_eq!(ids("ferris"), vec![row.clone()]);
        assert!(ids("rustacean").is_empty());
        // And a full reindex gives the same answer.
        reindex(&conn, dir.path(), &w).unwrap();
        assert_eq!(ids("ferris"), vec![row]);
    }

    #[test]
    fn the_tags_of_database_rows_are_listed_and_narrow_the_search() {
        let (conn, dir) = setup();
        let w = ws(dir.path());
        let tags_db = |rust: &str| {
            json!({ "properties": [{ "id": "title", "name": "Name", "type": "title" },
                { "id": "tags", "name": "Tags", "type": "multiSelect", "options": [
                    { "id": "o-rust", "name": rust, "color": "blue" }, { "id": "o-tips", "name": "tips", "color": "green" },
                    { "id": "o-idle", "name": "unused", "color": "red" }] },
                { "id": "state", "name": "State", "type": "select", "options": [{ "id": "o-done", "name": "done", "color": "gray" }] }],
                "views": [] })
        };
        let other_db = json!({ "properties": [{ "id": "title", "name": "Name", "type": "title" },
            { "id": "kinds", "name": "Kinds", "type": "multiSelect", "options": [{ "id": "k-rust", "name": "rust", "color": "orange" }] }],
            "views": [] });
        let db = create_database(&conn, dir.path(), &w, None, tags_db("rust"))
            .unwrap()
            .id;
        let db2 = create_database(&conn, dir.path(), &w, None, other_db)
            .unwrap()
            .id;
        let a = create(&conn, dir.path(), &w, Some(&db)).unwrap().id;
        let b = create(&conn, dir.path(), &w, Some(&db)).unwrap().id;
        let c = create(&conn, dir.path(), &w, Some(&db2)).unwrap().id;
        let gone = create(&conn, dir.path(), &w, Some(&db)).unwrap().id;
        patch_properties(
            &conn,
            dir.path(),
            &a,
            patch(json!({ "tags": ["o-rust", "o-tips"], "state": "o-done" })),
        )
        .unwrap();
        patch_properties(&conn, dir.path(), &b, patch(json!({ "tags": ["o-tips"] }))).unwrap();
        patch_properties(&conn, dir.path(), &c, patch(json!({ "kinds": ["k-rust"] }))).unwrap();
        patch_properties(
            &conn,
            dir.path(),
            &gone,
            patch(json!({ "tags": ["o-idle"] })),
        )
        .unwrap();
        trash(&conn, dir.path(), &gone).unwrap();

        // Names used by rows still in use, once each, by name; a select is not a tag.
        let names: Vec<(String, String)> = crate::domain::search::tags(&conn, &w)
            .unwrap()
            .into_iter()
            .map(|t| (t.name, t.color))
            .collect();
        assert_eq!(
            names,
            vec![
                ("rust".into(), "blue".into()),
                ("tips".into(), "green".into())
            ]
        );

        let found = |tags: &[&str]| -> Vec<String> {
            let tags: Vec<String> = tags.iter().map(|t| t.to_string()).collect();
            let mut ids: Vec<String> = crate::domain::search::search(&conn, &w, "", &tags)
                .unwrap()
                .into_iter()
                .map(|h| h.page.id)
                .collect();
            ids.sort();
            ids
        };
        let mut rust_rows = vec![a.clone(), c.clone()];
        rust_rows.sort();
        // The same name in two databases is one tag.
        assert_eq!(found(&["rust"]), rust_rows);
        assert_eq!(found(&["rust", "tips"]), vec![a.clone()]);
        assert!(found(&["unused"]).is_empty());

        // Renaming the option follows through.
        set_database(&conn, dir.path(), &db, tags_db("ferris")).unwrap();
        assert_eq!(found(&["ferris"]), vec![a.clone()]);
        assert_eq!(found(&["rust"]), vec![c]);
    }

    #[test]
    fn empty_trash_copes_with_a_subpage_trashed_before_its_parent() {
        let (conn, dir) = setup();
        let w = ws(dir.path());
        let parent = create(&conn, dir.path(), &w, None).unwrap().id;
        let child = create(&conn, dir.path(), &w, Some(&parent)).unwrap().id;
        let other = create(&conn, dir.path(), &w, None).unwrap().id;
        trash(&conn, dir.path(), &other).unwrap();
        std::thread::sleep(std::time::Duration::from_millis(3));
        trash(&conn, dir.path(), &child).unwrap();
        std::thread::sleep(std::time::Duration::from_millis(3));
        trash(&conn, dir.path(), &parent).unwrap();
        assert_eq!(list_trash(&conn, &w).unwrap().len(), 3);

        let mut deleted = empty_trash(&conn, dir.path(), &w).unwrap();
        deleted.sort();

        let mut expected = vec![parent, child, other];
        expected.sort();
        assert_eq!(deleted, expected);
        assert!(list_trash(&conn, &w).unwrap().is_empty());
    }

    #[test]
    fn purge_leaves_a_live_page_that_sits_under_a_trashed_one() {
        let (conn, dir) = setup();
        let w = ws(dir.path());
        let parent = create(&conn, dir.path(), &w, None).unwrap().id;
        trash(&conn, dir.path(), &parent).unwrap();
        // Another Mac added a subpage while this one was trashing the parent.
        let mut live = create(&conn, dir.path(), &w, None).unwrap();
        live.parent_id = Some(parent.clone());
        store::write(&ws_dir(dir.path()), &live).unwrap();
        reindex(&conn, dir.path(), &w).unwrap();

        assert_eq!(
            purge(&conn, dir.path(), &parent).unwrap(),
            vec![parent.clone()]
        );

        assert!(file(dir.path(), &live.id).exists());
        // Still a page of the workspace (the tree shows a page whose parent is gone at the top).
        let listed: Vec<String> = list(&conn, &w).unwrap().into_iter().map(|p| p.id).collect();
        assert_eq!(listed, vec![live.id]);
    }

    #[test]
    fn a_page_cannot_be_moved_into_a_database_but_rows_can_be_reordered() {
        let (conn, dir) = setup();
        let w = ws(dir.path());
        let db = create_database(&conn, dir.path(), &w, None, def())
            .unwrap()
            .id;
        let page = create(&conn, dir.path(), &w, None).unwrap().id;
        let row_a = create(&conn, dir.path(), &w, Some(&db)).unwrap().id;
        let row_b = create(&conn, dir.path(), &w, Some(&db)).unwrap().id;

        assert!(matches!(
            move_to(&conn, dir.path(), &page, Some(&db), None),
            Err(AppError::InvalidInput(_))
        ));
        assert!(move_to(&conn, dir.path(), &row_b, Some(&db), Some(&row_a)).is_ok());
    }

    #[test]
    fn import_keeps_the_tags_set_aside_by_the_conversion() {
        let (conn, dir) = setup();
        let w = ws(dir.path());
        let id = "0b6f1a52-3c4d-4e5f-8a9b-0c1d2e3f4a5b";
        let mut first = imported(id, None, "Old");
        first.extra.insert("legacyTags".into(), json!(["t1", "t2"]));
        import(&conn, dir.path(), &w, first).unwrap();

        import(&conn, dir.path(), &w, imported(id, None, "New")).unwrap();

        let page = get(&conn, dir.path(), id).unwrap();
        assert_eq!(
            (page.title.as_str(), &page.extra["legacyTags"]),
            ("New", &json!(["t1", "t2"]))
        );
    }
}
