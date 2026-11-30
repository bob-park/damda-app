# Damda Notes App — Plan 2: Workspaces, Attachments and Page Tools Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Add workspaces, trash, attachments (images, files, covers), page links, callout / table-of-contents / sub-page / bookmark blocks, tags, and search to Damda.

**Architecture:** The notes folder gains one sub-folder per workspace (`workspaces/<id>/`), each holding its own pages, attachments and tag list; files stay the source of truth and `app.db` stays a rebuildable index (now also holding tags and a full-text table). Every page command finds its workspace through the index, so the frontend keeps addressing pages by id. Attachments are referenced from page content by a relative `attachment://` reference and resolved to a file URL only when shown.

**Tech Stack:** as Plan 1, plus `tauri-plugin-opener` 2 (Rust + `@tauri-apps/plugin-opener`), `reqwest` 0.13 (already in the lock file through the updater), Tauri's `protocol-asset` feature, SQLite FTS5 with the trigram tokenizer (bundled SQLite 3.5x).

**Spec:** [`docs/superpowers/specs/2026-11-30-notes-app-design.md`](../specs/2026-11-30-notes-app-design.md) (Korean). This plan covers §5.1 (search, trash, tags under the title), §5.2 (workspaces, tags, trash; no databases), §5.3 (attachments folder), §5.6 (custom blocks, images, files, links, page links, covers), §5.9 (tray "New page"). Plan 1 is [`2026-11-30-notes-app-1-foundation.md`](./2026-11-30-notes-app-1-foundation.md); read its Global Constraints, they all still apply.

## Global Constraints

- All work stays on `feature/notes-app` (user decision). No new branch, no push, no PR without being asked.
- Follow `AGENTS.md`, `CLAUDE.md`, `docs/agents/**`. Domain core never imports `tauri`. Colors only in `globals.css`; text only in `src/shared/i18n/{en,ko}.ts`; no `null` in TS types (Rust `None` is an absent key).
- **Dependencies approved for this plan only** (ask before anything else): Cargo `tauri-plugin-opener = "2"`, `reqwest = { version = "0.13", default-features = false, features = ["rustls-tls"] }`, tauri feature `protocol-asset`; npm `@tauri-apps/plugin-opener` `^2`.
- Never edit `0001_init.sql` or `0002_pages.sql`. Never put SQLite files in the notes folder.
- A page, tag or workspace file must stay readable by other app versions: unknown JSON fields survive a rewrite.
- **Nothing is deleted from disk except by an explicit "delete forever" the user confirmed.** Migrations move files; they never remove a source before the destination is written.
- The developer's real notes live in `~/Library/Application Support/com.bobpark.damda/`. Manual checks create pages named with a `ZZ-test` prefix and delete only those. Never `rm` by glob there.
- Each task ends with the five checks green and, for UI tasks, a look at the running app in light and dark, Korean and English.
- The Mac's input source may be Korean: shortcuts match `KeyboardEvent.code` as well as `key`.

## Review Focus

1. A notes folder in the Plan 1 layout (`pages/*.json` at the root, `format.json` v1) is opened by this version: every page must appear in one default workspace, and a crash half-way through the move must lose nothing. → Task 1.
2. A page is deleted forever while one of its attachments is open in another app, or the attachment file is already missing: the purge must finish and report nothing fatal. → Task 4.
3. A page whose content references an attachment that is not on disk (not yet synced, or removed): the editor must open and show a broken-file placeholder, not fail to load. → Task 5.
4. Search text with FTS operators, quotes, a single Hangul syllable or an emoji (`"`, `*`, `NEAR(`, `가`, `🍚`): must return matches or nothing, never an SQL/FTS error. → Task 9.
5. A bookmark URL that times out, redirects to a 10 MB page, returns non-HTML, or points at `file://` / `localhost`: the block must fall back to the plain URL and the app must not hang or read local files. → Task 8.

---

### Task 1: Workspace folders and migration of the Plan 1 layout (Rust store)

**Files:**
- Create: `src-tauri/src/domain/workspaces/{mod.rs,model.rs,store.rs}`
- Modify: `src-tauri/src/domain/mod.rs`, `src-tauri/src/domain/pages/store.rs` (every function takes the workspace root instead of the notes root; signatures unchanged otherwise)

**On-disk layout (format version 2):**

```text
format.json                          {"version":2}
workspaces/<ws_id>/workspace.json    { id, name, icon?, position, createdAt, …unknown fields }
workspaces/<ws_id>/pages/<id>.json
workspaces/<ws_id>/attachments/<page_id>/<file>     (Task 5)
workspaces/<ws_id>/tags.json                         (Task 7)
```

**Interfaces — Produces:**

```rust
// workspaces/model.rs
pub struct Workspace { pub id: String, pub name: String, pub icon: Option<String>, pub position: f64,
                       pub created_at: i64, #[serde(flatten)] pub extra: Map<String, Value> }   // camelCase
// workspaces/store.rs
pub fn init(notes_dir: &Path, default_name: &str) -> AppResult<()>; // creates the layout; migrates v1; ensures ≥1 workspace
pub fn dir(notes_dir: &Path, ws_id: &str) -> AppResult<PathBuf>;    // validates the id (uuid)
pub fn read_all(notes_dir: &Path) -> AppResult<Vec<Workspace>>;     // skips unreadable ones with a warning
pub fn write(notes_dir: &Path, ws: &Workspace) -> AppResult<()>;    // atomic, creates pages/
pub fn remove_empty(notes_dir: &Path, ws_id: &str) -> AppResult<()>; // InvalidInput if pages/ holds any *.json
```

Migration v1 → v2, in this order so a crash at any point is recoverable on the next start: create the default workspace (`workspace.json`, name = `default_name`), `rename` each `pages/<id>.json` into it one by one, remove the then-empty root `pages/`, write `format.json` v2 last. If v1 `pages/` and a `workspaces/` folder both exist (crash mid-way), continue moving into the workspace with the lowest `position`. A `format.json` version above 2 → `AppError::SchemaTooNew`.

- [ ] **Step 1: Write failing tests** in `workspaces/store.rs`:

```rust
#[test] fn init_on_an_empty_folder_creates_one_workspace_and_format_2()
#[test] fn init_is_idempotent()                                   // second call adds no workspace
#[test] fn migrates_v1_pages_into_a_default_workspace()           // Review Focus 1: 3 pages + a .tmp + notes.txt
// → all three readable under the workspace, the .tmp and notes.txt moved too or left in place but not deleted,
//   root pages/ gone only if empty, format.json == {"version":2}
#[test] fn resumes_a_migration_that_stopped_half_way()            // one page already moved, two still at the root
#[test] fn refuses_a_newer_format()                               // {"version":3} → SchemaTooNew, nothing touched
#[test] fn unknown_workspace_fields_survive_a_rewrite()
#[test] fn remove_empty_refuses_a_workspace_with_pages()
#[test] fn dir_rejects_ids_that_are_not_uuids()
```

- [ ] **Step 2: Run** `cargo test --manifest-path src-tauri/Cargo.toml --lib workspaces::` → fails to compile.
- [ ] **Step 3: Implement** to the signatures above. Reuse `pages::model::is_valid_id`.
- [ ] **Step 4: Run** the tests → pass; existing `pages::store` tests still pass against a workspace root.
- [ ] **Step 5: Commit** `feat: add workspace folders and migrate the single-folder layout`.

---

### Task 2: Workspace index, domain API and commands

**Files:**
- Create: `src-tauri/src/shared/migrations/0003_workspaces.sql`, `src-tauri/src/domain/workspaces/{repository.rs,commands.rs}`
- Modify: `shared/db.rs`, `domain/pages/{mod.rs,repository.rs,commands.rs}`, `app/state.rs` (unchanged shape), `app/i18n.rs` (label `default_workspace`: "Personal" / "개인"), `lib.rs`

```sql
-- 0003_workspaces.sql — the index is rebuildable, so pages is recreated with its workspace.
DROP TABLE pages;
CREATE TABLE workspaces (id TEXT PRIMARY KEY, name TEXT NOT NULL, icon TEXT, position REAL NOT NULL, created_at INTEGER NOT NULL);
CREATE TABLE pages (
  id TEXT PRIMARY KEY, workspace_id TEXT NOT NULL, parent_id TEXT, title TEXT NOT NULL, icon TEXT, cover TEXT,
  kind TEXT NOT NULL, position REAL NOT NULL, created_at INTEGER NOT NULL, updated_at INTEGER NOT NULL, trashed_at INTEGER
);
CREATE INDEX pages_parent ON pages (workspace_id, parent_id, position);
```

**Interfaces:**
- Consumes: Task 1 store.
- Produces:

```rust
// workspaces/mod.rs (conn: &Connection, notes: &Path)
pub fn list(conn) -> AppResult<Vec<Workspace>>;                       // by position
pub fn create(conn, notes, name: &str) -> AppResult<Workspace>;       // name trimmed, 1..=80 chars else InvalidInput
pub fn rename(conn, notes, id: &str, name: &str) -> AppResult<Workspace>;
pub fn delete(conn, notes, id: &str) -> AppResult<()>;                // InvalidInput if it holds any page or is the last one
pub fn reindex_all(conn, notes) -> AppResult<()>;                     // workspaces table + every workspace's pages

// pages/mod.rs — changed signatures; `root` is gone, the workspace comes from the index
pub fn list(conn, ws_id: &str) -> AppResult<Vec<PageMeta>>;
pub fn create(conn, notes, ws_id: &str, parent_id: Option<&str>) -> AppResult<Page>;   // parent must be in ws_id
pub fn get(conn, notes, id: &str) -> AppResult<Page>;                 // looks up workspace_id; NotFound if not indexed
// rename / set_icon / save_content / move_to keep their arguments minus `root`, plus `notes`.
// move_to rejects a parent in another workspace with InvalidInput.
```

`PageMeta` gains `workspace_id: String` (serialized `workspaceId`). `Page` on disk does not store it: the folder is the truth.

Commands: `list_workspaces`, `create_workspace { name }`, `rename_workspace { id, name }`, `delete_workspace { id }`; `list_pages { workspaceId }`, `create_page { workspaceId, parentId? }`; the rest unchanged for the frontend. Startup: `workspaces::store::init(&notes_dir, labels.default_workspace)` then `workspaces::reindex_all`.

- [ ] **Step 1: Write failing tests** (`db::open_in_memory()` + tempdir): port every existing `pages::tests` case to the new signatures, and add:

```rust
#[test] fn pages_are_listed_per_workspace()
#[test] fn create_under_a_parent_from_another_workspace_is_rejected()
#[test] fn move_to_a_parent_in_another_workspace_is_rejected()        // file bytes unchanged
#[test] fn get_finds_the_page_without_being_told_its_workspace()
#[test] fn delete_refuses_a_workspace_with_pages_and_the_last_workspace()
#[test] fn reindex_all_rebuilds_workspaces_and_pages_from_files()
#[test] fn workspace_names_are_trimmed_and_bounded()
// shared/db.rs
#[test] fn migration_3_recreates_pages_with_a_workspace_column()      // v2 DB with a pages row → opens, pages empty, settings intact
```

- [ ] **Step 2: Run** → fail. **Step 3: Implement.** **Step 4: Run** → pass; layering grep prints nothing.
- [ ] **Step 5: Commit** `feat: index workspaces and scope pages to them`.

---

### Task 3: Workspace switcher and per-workspace layout (frontend)

**Files:**
- Create: `src/domain/workspaces/{apis/workspaces.ts,apis/workspaces.dto.ts,queries/workspaces.tsx,components/WorkspaceSwitcher.tsx,store/.gitkeep}`, `src/utils/workspaceLayout.ts` + test
- Modify: `src/domain/pages/{apis,queries}/*`, `src/domain/pages/store/{pages.state.ts,slice.ts}`, `src/app/_components/Sidebar.tsx`, `src/app/App.tsx`, i18n

**Interfaces — Produces:**

```ts
// workspaceLayout.ts — pure
export interface Layout { tabs: string[]; activeTabId?: string; expandedIds: string[] }
export interface Saved { workspaceId?: string; layouts: Record<string, Layout>; sidebarCollapsed: boolean; outlineCollapsed: boolean }
/** Reads the stored JSON. A Plan 1 value ({ tabs, activeTabId, expandedIds, … }) becomes the layout of `fallbackId`. */
export function parseSaved(raw: string | undefined, fallbackId: string | undefined): Saved;
/** The workspace to show: the saved one if it still exists, else the first. */
export function pickWorkspace(savedId: string | undefined, ids: string[]): string | undefined;

// pages.state.ts — additions
workspaceId?: string;
setWorkspace: (id: string) => void;   // stores the current layout under the old id, loads the new one
// usePages(), usePageCreate() read workspaceId from the store; PAGES_QUERY_KEY becomes pagesQueryKey(workspaceId)
```

Behaviour: the switcher sits at the top of the sidebar, level with the tab bar (it replaces the empty drag strip; its own empty space stays a drag region and it starts right of the traffic lights). It shows the current workspace's name; clicking opens a `role="menu"` listing workspaces (`menuitemradio`), then "New workspace…", "Rename…", "Delete" (disabled with a hint unless empty and not the last). New and Rename use an inline text field in the menu, Enter confirms, Escape cancels. Switching flushes the editor (unmount) and shows that workspace's tree and tabs. ⌘1…⌘9 switch to the n-th workspace.

i18n: `workspaces.{switcher,new,rename,delete,deleteHint,namePlaceholder}`.

- [ ] **Step 1: Write failing tests** `workspaceLayout.test.ts`: `parses the per-workspace shape`, `adopts a Plan 1 layout for the fallback workspace`, `tolerates garbage and missing storage`, `pickWorkspace keeps a saved id that exists and falls back to the first`.
- [ ] **Step 2: Run** `yarn test` → fail. **Step 3: Implement** utils, slice, queries, switcher.
- [ ] **Step 4: Verify in the running app**: the Plan 1 pages appear in "개인"/"Personal" with their tabs restored; create a second workspace, add a `ZZ-test` page, switch back and forth (tabs and expansion follow), rename, try to delete a non-empty one (disabled), delete the emptied one. Light/dark, ko/en.
- [ ] **Step 5: Five checks. Commit** `feat: add workspace switcher and per-workspace tabs`.

---

### Task 4: Trash

**Files:**
- Modify: `domain/pages/{mod.rs,repository.rs,commands.rs,store.rs}`, `src/domain/pages/{apis,queries}/*`, `PageTreeRow.tsx`, `src/app/_components/Rail.tsx`, `src/app/App.tsx`, i18n
- Create: `src/domain/pages/components/TrashPanel.tsx`, `src/shared/components/dialog/ConfirmDialog.tsx`

**Interfaces — Produces:**

```rust
pub fn trash(conn, notes, id: &str) -> AppResult<Vec<String>>;      // sets trashed_at = now on the page and every descendant; returns their ids
pub fn restore(conn, notes, id: &str) -> AppResult<Vec<String>>;    // clears it on the page and the descendants trashed in the same action (same trashed_at);
                                                                     // if its parent is trashed or gone, the page moves to the top level
pub fn list_trash(conn, ws_id: &str) -> AppResult<Vec<PageMeta>>;   // only the roots of each trashed subtree, newest first
pub fn purge(conn, notes, id: &str) -> AppResult<Vec<String>>;      // InvalidInput unless trashed; deletes page files, then attachment folders, then index rows
```

Commands `trash_page`, `restore_page`, `list_trash { workspaceId }`, `purge_page`. Frontend: row menu gains "Move to trash" (no confirmation: it is undoable); tabs of trashed pages close. The rail gets a Trash button; it shows `TrashPanel` in place of the tree: each entry has Restore and "Delete forever", the latter behind `ConfirmDialog` (native `<dialog>`, focus on Cancel, destructive button in the `error` color, text names the page and the number of sub-pages). `purge` failing to remove an attachment folder logs a warning and continues: the page file is already gone.

- [ ] **Step 1: Write failing tests:**

```rust
#[test] fn trash_hides_the_page_and_its_descendants_from_the_tree()
#[test] fn restore_brings_back_the_subtree_trashed_together_but_not_an_earlier_trashed_child()
#[test] fn restore_under_a_trashed_parent_moves_the_page_to_the_top_level()
#[test] fn list_trash_shows_only_subtree_roots()
#[test] fn purge_requires_the_page_to_be_in_the_trash()
#[test] fn purge_removes_files_and_survives_a_missing_attachment_folder()   // Review Focus 2
```

- [ ] **Step 2–3:** fail, implement. **Step 4:** verify in the app with `ZZ-test` pages (trash a parent, restore, delete forever with the dialog; keyboard only once). **Step 5:** five checks, commit `feat: add trash with restore and delete forever`.

---

### Task 5: Attachments — images and files

**Files:**
- Create: `src-tauri/src/domain/pages/attachments.rs`, `src/utils/attachmentRef.ts` + test
- Modify: `Cargo.toml` (`tauri` feature `protocol-asset`, `tauri-plugin-opener`), `tauri.conf.json` (`app.security.assetProtocol: { enable: true, scope: ["$APPDATA/notes/**"] }`), `capabilities/default.json` (`opener:allow-open-path` scoped to `$APPDATA/notes/**`, `opener:allow-open-url` for `http(s)`), `package.json`, `lib.rs`, `domain/pages/commands.rs`, `PageEditor.tsx`, `editorSchema.ts`

**Interfaces — Produces:**

```rust
// attachments.rs — no tauri
/// Stores `bytes` as attachments/<page_id>/<uuid>.<ext> and returns the file name. `ext` comes from `name`,
/// lowercased, [a-z0-9]{1,8} only, else "bin". Rejects more than 200 MB with InvalidInput.
pub fn save(ws_dir: &Path, page_id: &str, name: &str, bytes: &[u8]) -> AppResult<String>;
pub fn path(ws_dir: &Path, page_id: &str, file: &str) -> AppResult<PathBuf>;   // validates both parts; no traversal
pub fn remove_all(ws_dir: &Path, page_id: &str) -> AppResult<()>;              // missing folder is Ok
```

```ts
// attachmentRef.ts — what page content stores; never an absolute path, so the folder can move (iCloud)
export const toRef = (pageId: string, file: string) => `attachment://${pageId}/${file}`;
export function parseRef(url: string): { pageId: string; file: string } | undefined;   // strict: uuid + [a-z0-9-]+.[a-z0-9]+
```

Commands: `save_attachment { pageId, name, bytes: number[] | Uint8Array }` → file name (raw `tauri::ipc::Request` body if the typed argument is too slow for 20 MB; measure first), `attachment_path { pageId, file }` → absolute path string. Editor: `uploadFile` saves and returns `toRef(...)`; `resolveFileUrl` turns a ref into `convertFileSrc(path)` and passes every other URL through; a ref that cannot be resolved yields a URL that fails to load, and BlockNote's own broken-image state shows (Review Focus 3: the page must still open). The file block's "open" action calls the opener plugin with the resolved path. Paste and drop of images go through the same `uploadFile`.

- [ ] **Step 1: Write failing tests:**

```rust
#[test] fn save_writes_under_the_page_and_keeps_a_safe_extension()     // "Screen Shot.PNG" → <uuid>.png ; "x.tar.gz" → .gz ; "noext" → .bin ; "a.<script>" → .bin
#[test] fn path_rejects_traversal_in_either_part()                     // "../x", "a/b.png", "..", absolute
#[test] fn remove_all_is_ok_when_nothing_was_stored()
#[test] fn rejects_oversized_input()
```
```ts
test('round-trips a reference'); test('rejects other schemes, traversal and odd names');
```

- [ ] **Step 2–3:** fail, implement. **Step 4: Verify in the app** on a `ZZ-test` page: paste a screenshot, drag an image, `/image` upload, resize, caption; `/file` with a PDF and open it; relaunch — all still show; delete the attachment file by hand and reopen the page (placeholder, page loads); purge the page — its attachment folder is gone. **Step 5:** five checks, commit `feat: store image and file attachments beside the pages`.

---

### Task 6: Links, page links, cover and image icon

**Files:**
- Create: `src/utils/pageLink.ts` + test
- Modify: `PageEditor.tsx`, `PageTitle.tsx`, `PageTreeRow.tsx`, `TabBar.tsx`, `domain/pages/{model.rs,mod.rs,commands.rs}`, i18n

**Interfaces — Produces:**

```ts
export const pageLink = (id: string) => `damda://page/${id}`;
export function parsePageLink(href: string): string | undefined;        // the page id, or undefined
export function linkTarget(href: string): { kind: 'page'; id: string } | { kind: 'external'; url: string } | { kind: 'blocked' };
// external only for http:, https:, mailto: — everything else (file:, javascript:, data:, custom schemes) is blocked
```
```rust
pub cover: Option<String>   // on Page and PageMeta: an attachment file name of that page
pub fn set_cover(conn, notes, id: &str, cover: Option<&str>) -> AppResult<PageMeta>;
// `icon` stays one field: an emoji, or "attachment:<file>" for an image icon
```

Behaviour: clicking a link in the editor never navigates the webview. `page` → `openPage(id)` (⌘-click: new tab), or a toast-style `ErrorAlert` with `pages.linkMissing` when the page is not in the current workspace's list; `external` → opener plugin; `blocked` → nothing. Row menu gains "Copy link" (writes `pageLink(id)` as text; pasting it onto selected text makes a link through BlockNote's default handler). `PageTitle` gets "Add cover" / "Change cover" / "Remove" (cover shown full-width, 180px, `object-cover`) and the icon editor gets an "Upload image" choice; tree rows and tabs render an image icon at 16px.

- [ ] **Step 1: Write failing tests** `pageLink.test.ts`: `round-trips a page link`, `http, https and mailto are external`, `file:, javascript:, data: and unknown schemes are blocked`, `a damda:// link with a bad id is blocked`; Rust `set_cover_sets_and_clears_and_survives_a_rewrite`.
- [ ] **Step 2–3:** fail, implement. **Step 4:** verify in the app (external link opens the browser, page link opens the tab, missing page shows the message, cover and image icon survive a relaunch). **Step 5:** five checks, commit `feat: add page links, safe external links, covers and image icons`.

---

### Task 7: Tags

**Files:**
- Create: `src-tauri/src/domain/tags/{mod.rs,model.rs,store.rs,repository.rs,commands.rs}`, `src-tauri/src/shared/migrations/0004_tags.sql`, `src/domain/tags/{apis,queries,components}/*`, `src/utils/tagColors.ts` + test
- Modify: `domain/pages/model.rs` (`tags: Vec<String>` of tag ids, `#[serde(default)]`), `PageMeta`, `PageTitle.tsx`, `globals.css` (tag color tokens, light + dark), i18n

```sql
CREATE TABLE tags (id TEXT PRIMARY KEY, workspace_id TEXT NOT NULL, name TEXT NOT NULL, color TEXT NOT NULL, position REAL NOT NULL);
CREATE TABLE page_tags (page_id TEXT NOT NULL, tag_id TEXT NOT NULL, PRIMARY KEY (page_id, tag_id));
CREATE INDEX page_tags_tag ON page_tags (tag_id);
```

`workspaces/<ws>/tags.json` is the truth: `{ "tags": [ { id, name, color, position, … } ] }`, written atomically. Colors are names, not values: `gray | brown | orange | yellow | green | blue | purple | pink | red`; `globals.css` maps each to a background/text pair per theme at 4.5:1.

**Interfaces — Produces:**

```rust
pub fn list(conn, ws_id) -> AppResult<Vec<Tag>>;                       // by position
pub fn create(conn, notes, ws_id, name: &str) -> AppResult<Tag>;       // trimmed, 1..=40 chars; a name that exists (case-insensitive) returns that tag; color = next in the list
pub fn update(conn, notes, id, name: Option<&str>, color: Option<&str>) -> AppResult<Tag>;  // unknown color → InvalidInput
pub fn delete(conn, notes, id) -> AppResult<()>;                       // removes the id from every page file that has it, then tags.json, then the index
pub fn set_page_tags(conn, notes, page_id, tag_ids: &[String]) -> AppResult<PageMeta>;      // unknown ids are dropped; order kept; duplicates removed
```

UI: a row of chips under the title; "+" opens a picker (`role="listbox"`, type to filter, Enter picks, typing a new name offers "Create ‘name’"); each option has a ⋯ menu for rename, color and delete (delete confirms with `ConfirmDialog`, naming how many pages use it). Clicking a chip opens search filtered by that tag (Task 9). Pages reference a tag that no longer exists (deleted on another Mac) → the chip is not shown and the id is kept in the file.

- [ ] **Step 1: Write failing tests:**

```rust
#[test] fn create_returns_the_existing_tag_for_the_same_name_ignoring_case()
#[test] fn delete_removes_the_tag_from_every_page_file()
#[test] fn set_page_tags_drops_unknown_ids_and_duplicates()
#[test] fn an_unknown_tag_id_in_a_page_file_survives_other_edits()      // rename the page: the id is still in the file
#[test] fn reindex_rebuilds_tags_and_page_tags_from_files()
#[test] fn tags_are_separate_per_workspace()
```
```ts
test('every tag color has a class and the next color cycles');
```

- [ ] **Step 2–3:** fail, implement. **Step 4:** verify in the app on `ZZ-test` pages, light/dark, ko/en. **Step 5:** five checks, commit `feat: add tags per workspace`.

---

### Task 8: Callout, table of contents, sub-page and bookmark blocks

**Files:**
- Create: `src/domain/pages/components/blocks/{Callout.tsx,TableOfContents.tsx,SubPage.tsx,Bookmark.tsx}`, `src-tauri/src/domain/bookmarks/{mod.rs,commands.rs}` (+ `domain/mod.rs`), `src/domain/bookmarks/{apis,queries}/*`, `src/utils/slashItems.ts`
- Modify: `Cargo.toml` (`reqwest`), `editorSchema.ts`, `PageEditor.tsx`, `globals.css`, i18n

**Interfaces — Produces:**

```rust
// bookmarks/mod.rs — parsing is pure and tested; fetching is a thin async wrapper
pub struct LinkPreview { pub url: String, pub title: Option<String>, pub description: Option<String>, pub icon: Option<String> } // camelCase
/// og:title / twitter:title / <title>, og:description / meta description, the first rel~=icon href made absolute. Entities decoded, whitespace collapsed, 300 chars max each.
pub fn parse_preview(url: &str, html: &str) -> LinkPreview;
/// Only http/https, host must not be localhost or a private/loopback/link-local address (checked after DNS and after each redirect, max 5),
/// 5 s timeout, reads at most 512 KB, only text/html. Any failure → Ok(LinkPreview { url, ..None }).
pub async fn fetch_preview(url: &str) -> AppResult<LinkPreview>;
```

Blocks (all `createReactBlockSpec`, registered in `editorSchema.ts`, each with a slash-menu item and ko/en titles):
- `callout`: props `emoji` (default 💡), `color` (a tag color name, default `gray`); inline content. Clicking the emoji edits it.
- `toc`: no content; renders `buildOutline(editor.document)` as links that scroll like the outline panel; empty → `outline.empty`.
- `subPage`: prop `pageId`; no content; shows the page's icon and title from the list cache, click opens it; a page that is trashed or missing shows `pages.linkMissing` struck through. The slash item "Page" creates a child page of the current page and inserts this block.
- `bookmark`: props `url`, `title`, `description`, `icon`; no content. Renders a card (title, description clamped to 2 lines, host, icon); with no title it shows the URL alone. Click opens the URL (Task 6 `linkTarget`). Created from the slash item "Bookmark" (asks for a URL inline) and from pasting a bare URL into an empty paragraph, which shows a two-item menu: "Bookmark" / "Link" (Escape = Link). The preview is fetched once on creation and stored in the props, so the card renders offline. The remote icon is shown with `referrerpolicy="no-referrer"`; if it fails to load, a generic link glyph replaces it.

- [ ] **Step 1: Write failing tests:**

```rust
#[test] fn prefers_og_tags_then_twitter_then_title()
#[test] fn resolves_a_relative_icon_against_the_page_url()
#[test] fn decodes_entities_and_collapses_whitespace_and_truncates()
#[test] fn returns_only_the_url_for_html_without_metadata_or_for_garbage()
#[test] fn refuses_non_http_schemes_and_private_hosts()               // Review Focus 5: file://, ftp://, http://localhost, 127.0.0.1, 10.0.0.1, 169.254.1.1, [::1]
#[tokio::test] async fn a_slow_or_huge_or_non_html_response_falls_back_to_the_url()   // local test server; if tokio's test macro is not already available through tauri, drive it with tauri::async_runtime::block_on
```

- [ ] **Step 2–3:** fail, implement. **Step 4:** verify in the app: each block by slash menu and survives a relaunch; a real URL makes a card; a nonsense host falls back to the URL within ~5 s without freezing typing; old pages with unknown block types still open. **Step 5:** five checks, commit `feat: add callout, contents, sub-page and bookmark blocks`.

---

### Task 9: Search

**Files:**
- Create: `src-tauri/src/shared/migrations/0005_search.sql`, `src-tauri/src/domain/search/{mod.rs,repository.rs,commands.rs}`, `src/domain/search/{apis,queries,components/SearchDialog.tsx}`, `src/utils/blockText.ts` + test (shares `inlineText` with `outline.ts`)
- Modify: `domain/pages/mod.rs` (index text on create / rename / save / trash / restore / purge / reindex), `Rail.tsx`, `Sidebar.tsx`, `App.tsx`, i18n

```sql
CREATE VIRTUAL TABLE page_text USING fts5(page_id UNINDEXED, workspace_id UNINDEXED, title, body, tokenize = 'trigram');
```

**Interfaces — Produces:**

```rust
/// Plain text of a BlockNote document: every text run, table cell and code block, blocks separated by newlines. Tolerates any JSON.
pub fn block_text(content: &serde_json::Value) -> String;
pub struct SearchHit { pub page: PageMeta, pub snippet: String }   // snippet: ~80 chars around the first body match, or ""
/// Not-trashed pages of `ws_id` whose title or body contains `query` (case-insensitive substring) and that carry every tag in `tag_ids`.
/// Empty query + tags → all pages with those tags, newest first. Title matches rank above body matches. At most 50.
/// Queries shorter than 3 characters use LIKE on title and body; longer ones use FTS with the query quoted as one phrase.
pub fn search(conn, ws_id: &str, query: &str, tag_ids: &[String]) -> AppResult<Vec<SearchHit>>;
```

UI: one `SearchDialog` (native `<dialog>`, `role="combobox"` input + `listbox` results) opened by ⌘K (`key === 'k' || code === 'KeyK'`), the rail's Search button and a search field at the top of the sidebar. Typing searches after 150 ms; ↑↓ move, Enter opens (⌘Enter: new tab), Escape closes. Tag chips under the input narrow the results; clicking a tag chip on a page opens the dialog with that tag set. No results → `search.empty`.

- [ ] **Step 1: Write failing tests:**

```rust
#[test] fn block_text_collects_runs_tables_code_and_nested_children_and_ignores_non_blocks()
#[test] fn finds_a_page_by_title_and_by_body_and_ranks_title_first()
#[test] fn korean_substrings_match()                                   // "쿠버네티스 배포 팁" found by "배포", by "네티" and by "팁"
#[test] fn operators_quotes_and_emoji_are_treated_as_text()            // Review Focus 4: `"`, `*`, `NEAR(`, `a OR b`, `🍚`, `가` → Ok
#[test] fn trashed_pages_and_other_workspaces_are_excluded()
#[test] fn tag_filter_requires_every_tag_and_works_with_an_empty_query()
#[test] fn the_index_follows_save_rename_trash_restore_and_purge()
#[test] fn reindex_rebuilds_the_text_index()
```

- [ ] **Step 2–3:** fail, implement. **Step 4:** verify in the app with `ZZ-test` pages, including a 450-line code block, in ko/en and light/dark, keyboard only once. **Step 5:** five checks, commit `feat: add full-text search with tag filters`.

---

### Task 10: Tray "New page", docs, scenarios, review

**Files:**
- Modify: `src-tauri/src/app/{tray.rs,i18n.rs}` (item `new_page` "New Page" / "새 페이지": shows the main window and emits `pages://new`; `TabBar` listens and creates a page in the current workspace), `docs/agents/{architecture,structure,tech-stack,overview,configuration}.md`, `docs/agents/conventions/error-handling.md` if a code was added, `docs/development.md`
- Create: `docs/ui-scenarios/{10-workspaces,11-trash,12-attachments,13-tags-search}.md`

- [ ] **Step 1:** tray item + listener; verify from the tray with the window hidden.
- [ ] **Step 2:** update the docs to describe the code as it is (folder layout v2, workspaces, attachments and the asset scope, tags, search index, new commands and events, new dependencies).
- [ ] **Step 3:** five checks; paste the output in the report.
- [ ] **Step 4:** whole-branch code review limited to the commits of this plan, with this plan's Review Focus; then `better-interface` on the screens this plan changed, **with the app running**. Fix Critical / Important / `HIGH` that do not change the design; ask about the ones that do.
- [ ] **Step 5:** commit `docs: describe workspaces, attachments, tags and search`. Do not push.

## Not in this plan

- Moving a page between workspaces; deleting a workspace that still has pages.
- Databases, the inline database block, and filter / sort / group views (Plan 3). Search by tag is the only filtering here.
- iCloud (Plan 4): the folder layout above is what it will sync.
