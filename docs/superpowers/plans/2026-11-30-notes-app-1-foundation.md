# Damda Notes App — Plan 1: Foundation Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Turn the template into "Damda": a Mac app with a page tree, tabs, and a Notion-style block editor that autosaves every page as a JSON file in a local folder.

**Architecture:** Page files are the source of truth (`<notes_dir>/pages/<id>.json`); the existing SQLite `app.db` holds a rebuildable index used for the tree. A new `pages` domain (Rust + frontend, same name) owns both. The main window becomes layout C from the spec: icon rail, sidebar tree, tab bar, BlockNote editor, outline panel.

**Tech Stack:** Tauri 2, Rust (rusqlite, serde_json, uuid), React 19, React Query, Zustand, Tailwind 4 + daisyUI 5, BlockNote 0.57 (`@blocknote/core`, `react`, `mantine`, `code-block`, `xl-multi-column`).

**Spec:** [`docs/superpowers/specs/2026-11-30-notes-app-design.md`](../specs/2026-11-30-notes-app-design.md) (Korean). Read it first. This plan covers spec §5.1, §5.2 (plain pages only), §5.3 (local folder only), §5.6 (built-in blocks, columns, markdown paste, code highlighting), §5.9 (rename, license, Mac-only).

## The whole project is six plans

The spec covers several subsystems. Each gets its own plan, written when the previous one has landed, because later plans depend on the interfaces and experiment results of earlier ones. Each plan ends with a usable app and its own PR to `develop`.

| # | Plan | Spec sections |
| - | ---- | ------------- |
| **1** | **Foundation (this file)** | 5.1, 5.2, 5.3, 5.6 (partly), 5.9 (partly) |
| 2 | [Workspaces, attachments and page tools](./2026-11-30-notes-app-2-page-tools.md): workspaces, images, files, covers, bookmarks, callout / TOC / sub-page blocks, page links, tags, search, trash, tray "New page" | 5.1, 5.2, 5.6, 5.9 |
| 3 | [Databases](./2026-11-30-notes-app-3-databases.md): properties, table / list / board views, filter, sort, inline database block | 5.2, 5.7 |
| 4 | [iCloud](./2026-11-30-notes-app-4-icloud.md): folder mode, change polling, conflicts, pre-overwrite backups, settings section, live status row | 5.3–5.5 |
| 5 | [Notion import](./2026-11-30-notes-app-5-notion-import.md): Notion import | 5.8 |
| 6 | App and tray icons | 5.9 |

## Global Constraints

- Follow `AGENTS.md`, `CLAUDE.md` and `docs/agents/**`. Domain core (`mod.rs`, `model.rs`, `repository.rs`, `store.rs`) never imports `tauri`.
- macOS 14 or later only. No Windows or Linux code paths.
- **Ask the user before adding or changing any dependency** in `package.json` or `src-tauri/Cargo.toml`. The exact list for this plan is in Task 2 and Task 7.
- Never edit `src-tauri/src/shared/migrations/0001_init.sql`. New tables go in a new file.
- Never change the `version` fields by hand, never run `scripts/release-*`, `scripts/latest-json.mjs` or `gh release`.
- Colors only in `src/app/globals.css` (a new token needs a light and a dark value). User-visible text only in `src/shared/i18n/{en,ko}.ts`.
- Code and comments in English. Commit messages: `<prefix>: <subject>`, ending with the attribution lines the session provides.
- A page file must stay readable by other app versions: unknown JSON fields are preserved on rewrite.
- Never put SQLite files in the notes folder.
- Each task ends with the five checks green: `cargo test --manifest-path src-tauri/Cargo.toml --lib`, `cargo fmt --manifest-path src-tauri/Cargo.toml --check`, `yarn test`, `yarn typecheck`, `yarn lint`. Run `node`/`yarn` through mise.
- UI tasks are also checked in the running app (`yarn dotenv -e .env.development.local -- yarn tauri dev`) in light and dark, Korean and English.

## Review Focus

1. A page file written by a newer app version (extra JSON fields) is opened and saved by this version: the extra fields must survive. → test in Task 3.
2. A half-written or corrupt `*.json`, or a leftover `*.tmp`, sits in `pages/` at startup: the app must start, skip that file, and leave it on disk. → test in Task 4.
3. A page whose parent file is missing (not yet synced, or deleted): it must show at the top level of the tree, not disappear. → test in Task 6.
4. A page is dragged into one of its own descendants: the move must be rejected and nothing written. → test in Task 4.
5. The app quits or crashes within a second of typing: the last edit must not be lost on a normal quit, and a crash must never leave a truncated page file. → atomic-write test in Task 3; flush-on-hide check in Task 8.

---

### Task 1: iCloud Drive folder probe (throwaway experiment)

The spec (§5.4) asks for four experiments before the storage design is fixed. This task runs them and records the results. Nothing from it ships.

**Files:**
- Create (do not commit): `src-tauri/examples/icloud_probe.rs`
- Modify: `docs/superpowers/specs/2026-11-30-notes-app-design.md` (§5.4, replace the "먼저 실험으로 확인할 것" list with results)

- [ ] **Step 1: Write the probe.** A plain `fn main()` that, for `~/Library/Mobile Documents/com~apple~CloudDocs/DamdaProbe/`: creates the folder, writes `a.json`, reads it back, lists the directory printing each entry's file name, `len()`, and `std::os::macos::fs::MetadataExt::st_blocks()`, then prints any error with its `io::ErrorKind`.
- [ ] **Step 2: Run it unsigned.** `cargo run --manifest-path src-tauri/Cargo.toml --example icloud_probe`. Note whether macOS shows an access prompt, what happens on "Don't Allow" (error kind), and whether the folder appears in Finder's iCloud Drive.
- [ ] **Step 3: Evicted files.** In Finder, right-click `a.json` → "Remove Download". Run the probe again. Record: does the entry still list under the same name, what are `len` and `st_blocks`, does `read` block and download, or fail?
- [ ] **Step 4: Conflict copies.** If a second Mac is available, edit `a.json` on both while one is offline, reconnect, and record the name of the extra file iCloud creates. If no second Mac is at hand, record "not tested" and leave the question open for Plan 4.
- [ ] **Step 5: Upload state.** Check whether `xattr -l` or `brctl status` on a just-written file exposes an uploading state. Record what is available without native bindings.
- [ ] **Step 6: Record and clean up.** Write the findings into spec §5.4 in Korean, delete `DamdaProbe/` and `icloud_probe.rs`. If a result contradicts spec §5.3–5.5 (for example unsigned builds cannot write there at all), stop and tell the user before continuing.
- [ ] **Step 7: Commit** `docs: record iCloud Drive folder experiment results`.

---

### Task 2: Rename to Damda, GPL-3.0, Mac-only, window size

**Files:**
- Modify: `src-tauri/tauri.conf.json`, `package.json`, `src-tauri/Cargo.toml`, `src-tauri/Cargo.lock` (via cargo), `src-tauri/src/main.rs`, `bump-version-up.sh`, `scripts/bump-version-up.test.mjs`, `scripts/load-updater-key-macos.sh`, `scripts/release-macos.sh`, `scripts/latest-json.mjs`, `scripts/latest-json.test.mjs`, `README.md`, `AGENTS.md`, `docs/agents/overview.md`, `docs/agents/configuration.md`, `docs/agents/build-run.md`, `docs/agents/ui-testing.md`, `docs/development.md`, `docs/release.md`
- Create: `LICENSE`

`README.md` lines 39–50 hold the template's own rename checklist; follow it. Values:

| What | Old | New |
| ---- | --- | --- |
| productName, main window title | `App` | `Damda` |
| identifier | `com.bobpark.app` | `com.bobpark.damda` |
| npm / Cargo package | `template-rust-app` | `damda-app` |
| Rust lib | `template_rust_app_lib` | `damda_app_lib` |
| GitHub repo | `bob-park/template-rust-app` | `bob-park/damda-app` |
| keychain prefix (`APP_NAME`) | `template-rust-app` | `damda-app` |

- [ ] **Step 1: Ask the user** to confirm two things this task touches that project rules guard: editing the repo name inside the release scripts (they are edited, not run), and that the Windows scripts (`scripts/*.ps1`) stay untouched for now.
- [ ] **Step 2: Apply the renames** from the table to every file listed. Leave every `version` field as it is.
- [ ] **Step 3: `tauri.conf.json`.** `bundle.targets` → `["app", "dmg"]`; delete `plugins.updater.windows`; delete `icons/icon.ico` from `bundle.icon`; add `"bundle": { "macOS": { "minimumSystemVersion": "14.0" } }`; main window → `"width": 1200, "height": 800, "minWidth": 800, "minHeight": 500, "resizable": true, "dragDropEnabled": false` (the last one lets the webview receive HTML5 drag events; confirm the key name against the current Tauri 2 config docs).
- [ ] **Step 4: License.** Add the unmodified GPL-3.0 text as `LICENSE`. Set `"license": "GPL-3.0-only"` in `package.json` and `license = "GPL-3.0-only"` in `Cargo.toml`.
- [ ] **Step 5: Verify.** Five checks pass (`scripts/bump-version-up.test.mjs` and `latest-json.test.mjs` must pass with the new names). `yarn tauri dev` opens a 1200×800 window titled "Damda"; the data folder is `~/Library/Application Support/com.bobpark.damda/`.
- [ ] **Step 6: Commit** `build: rename the template to Damda and license it GPL-3.0`.

---

### Task 3: Page model and file store (Rust)

**Files:**
- Create: `src-tauri/src/domain/pages/model.rs`, `src-tauri/src/domain/pages/store.rs`, `src-tauri/src/domain/pages/mod.rs` (module declarations only for now)
- Modify: `src-tauri/src/domain/mod.rs`, `src-tauri/Cargo.toml` (`uuid = { version = "1", features = ["v4"] }` — **ask the user first**), `src-tauri/src/shared/error.rs`, `src/shared/i18n/en.ts`, `src/shared/i18n/ko.ts`

`store.rs` is a fourth domain-core file next to `repository.rs`: `repository.rs` owns SQL, `store.rs` owns page files. Neither imports `tauri`.

**On-disk layout** (under a root folder, `notes_dir`):

```text
format.json              {"version":1}
pages/<id>.json          one page
pages/<id>.json.tmp      in-flight write; ignored by readers
```

**Interfaces — Produces:**

```rust
// model.rs
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PageKind { Page, Database }

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Page {
    pub id: String,                 // uuid v4, lowercase hyphenated
    pub parent_id: Option<String>,
    pub title: String,
    pub icon: Option<String>,
    pub kind: PageKind,
    pub position: f64,              // order among siblings, ascending
    pub created_at: i64,            // unix millis
    pub updated_at: i64,
    pub trashed_at: Option<i64>,
    pub content: serde_json::Value, // BlockNote block array; `[]` when empty
    #[serde(flatten)]
    pub extra: serde_json::Map<String, serde_json::Value>, // fields this version does not know
}

/// `Page` without `content` and `extra`: what the index stores and the tree shows.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PageMeta { /* id, parent_id, title, icon, kind, position, created_at, updated_at, trashed_at */ }

impl Page { pub fn meta(&self) -> PageMeta; }
pub fn is_valid_id(id: &str) -> bool; // exactly a uuid; guards against path traversal

// store.rs
pub fn init(root: &Path) -> AppResult<()>;                   // creates root, pages/, format.json if absent
pub fn write(root: &Path, page: &Page) -> AppResult<()>;     // tmp file + fsync + rename
pub fn read(root: &Path, id: &str) -> AppResult<Page>;       // NotFound if absent
pub fn read_all(root: &Path) -> AppResult<Vec<Page>>;        // skips unreadable files, see Task 4
```

`AppError` gains `NotFound(String)` with code `NOT_FOUND` (the frontend closes the tab on it). Add `errors.NOT_FOUND` to both dictionaries: en "That page no longer exists.", ko "페이지를 찾을 수 없습니다."

- [ ] **Step 1: Write failing tests** in `store.rs` (`tempfile::tempdir()`):

```rust
#[test] fn write_then_read_round_trips()            // every field equal
#[test] fn unknown_fields_survive_a_rewrite()       // Review Focus 1
// write a file by hand containing `"tags":["a"],"schema":{"x":1}` → read → change title → write
// → re-read the raw JSON: "tags" and "schema" are still there, unchanged
#[test] fn read_missing_page_is_not_found()         // matches AppError::NotFound
#[test] fn write_leaves_no_tmp_file_and_replaces_whole_file()
// write a long page, then a short one with the same id: file parses, no `.tmp` remains
#[test] fn rejects_ids_that_are_not_uuids()         // read(root, "../x") → InvalidInput, nothing touched
#[test] fn init_is_idempotent_and_writes_format_version_1()
```

- [ ] **Step 2: Run** `cargo test --manifest-path src-tauri/Cargo.toml --lib pages::` → fails to compile.
- [ ] **Step 3: Implement** `model.rs` and `store.rs` to the signatures above. `write` writes `pages/<id>.json.tmp`, calls `sync_all`, then `fs::rename` over the final name. JSON is pretty-printed so iCloud conflict copies are diffable by a person.
- [ ] **Step 4: Run** the tests → pass. Run `cargo fmt`.
- [ ] **Step 5: Commit** `feat: add page model and atomic page file store`.

---

### Task 4: Page index and domain API (Rust)

**Files:**
- Create: `src-tauri/src/shared/migrations/0002_pages.sql`, `src-tauri/src/domain/pages/repository.rs`
- Modify: `src-tauri/src/shared/db.rs` (append to `MIGRATIONS`), `src-tauri/src/domain/pages/mod.rs`

```sql
-- 0002_pages.sql — a rebuildable index of the page files. No foreign key on parent_id:
-- files can arrive from another Mac in any order.
CREATE TABLE pages (
  id TEXT PRIMARY KEY,
  parent_id TEXT,
  title TEXT NOT NULL,
  icon TEXT,
  kind TEXT NOT NULL,
  position REAL NOT NULL,
  created_at INTEGER NOT NULL,
  updated_at INTEGER NOT NULL,
  trashed_at INTEGER
);
CREATE INDEX pages_parent ON pages (parent_id, position);
```

**Interfaces:**
- Consumes: Task 3 `Page`, `PageMeta`, `PageKind`, `store::{init, write, read, read_all}`.
- Produces (`domain/pages/mod.rs`, all `pub fn`, `conn: &Connection`, `root: &Path`):

```rust
pub fn reindex(conn, root) -> AppResult<usize>;   // make the index equal to the files; returns page count
pub fn list(conn) -> AppResult<Vec<PageMeta>>;    // not trashed, ordered by parent_id, position
pub fn get(root, id: &str) -> AppResult<Page>;
pub fn create(conn, root, parent_id: Option<&str>) -> AppResult<Page>; // kind Page, title "", appended last
pub fn rename(conn, root, id: &str, title: &str) -> AppResult<PageMeta>;
pub fn set_icon(conn, root, id: &str, icon: Option<&str>) -> AppResult<PageMeta>;
pub fn save_content(conn, root, id: &str, content: serde_json::Value) -> AppResult<PageMeta>;
/// Moves `id` under `parent_id` (None = top level), placed just before `before_id` (None = last).
pub fn move_to(conn, root, id: &str, parent_id: Option<&str>, before_id: Option<&str>) -> AppResult<PageMeta>;
```

Rules the API enforces:
- Every mutation reads the page file, changes it, sets `updated_at` to now, writes the file, then upserts the index row. File first, index second: the file is the truth.
- `rename` trims the title and caps it at 500 characters. An empty title is allowed (the UI shows "Untitled").
- `save_content` rejects a `content` that is not a JSON array with `InvalidInput`.
- `create` with a `parent_id` that is not in the index → `NotFound`.
- `move_to` rejects moving a page under itself or any descendant with `InvalidInput`, before writing anything.
- New position: last = max sibling position + 1.0; before a sibling = midpoint of that sibling and the one above it (or sibling − 1.0 when it is first). When the gap is below `1e-6`, rewrite all siblings to 1.0, 2.0, 3.0… and mark it `// ponytail: renumbers every sibling file; fine below a few thousand siblings`.
- `reindex` upserts every readable page file and deletes index rows that have no file. A file that fails to parse, or whose name is not `<uuid>.json`, is skipped with `log::warn!` and left on disk.

- [ ] **Step 1: Write failing tests** in `mod.rs` (`db::open_in_memory()` + `tempfile::tempdir()`):

```rust
#[test] fn create_appends_after_existing_siblings()
#[test] fn create_under_unknown_parent_is_not_found()
#[test] fn rename_trims_and_updates_file_and_index()
#[test] fn save_content_rejects_non_array_and_keeps_old_content()
#[test] fn move_to_before_sibling_orders_between()        // a,b,c → move c before b → a,c,b
#[test] fn move_into_own_descendant_is_rejected()         // Review Focus 4; file bytes unchanged
#[test] fn positions_are_renumbered_when_the_gap_runs_out() // 60 inserts before the same sibling stay ordered
#[test] fn reindex_rebuilds_an_empty_index_from_files()
#[test] fn reindex_drops_rows_whose_file_is_gone()
#[test] fn reindex_skips_corrupt_and_tmp_files_and_keeps_them() // Review Focus 2
// pages/ holds: one valid page, `<uuid>.json` containing `{"id":`, `<uuid>.json.tmp`, `notes.txt`
// → reindex returns 1, all four files still exist
#[test] fn list_excludes_trashed_pages()                  // set trashed_at in a file, reindex
```

Add to `shared/db.rs` tests:

```rust
#[test] fn migration_2_adds_pages_to_an_existing_v1_database()
// build a DB at user_version 1 with only 0001 applied, open() it → `pages` exists, settings rows intact
```

- [ ] **Step 2: Run** the tests → fail.
- [ ] **Step 3: Implement** `repository.rs` (`upsert`, `delete_missing`, `list`, `get_meta`, `siblings`, `ancestors`) and the `mod.rs` API.
- [ ] **Step 4: Run** tests → pass. Check the layering rule: `grep -rn "tauri::\|use tauri" src-tauri/src/domain src-tauri/src/shared | grep -v commands.rs` prints nothing.
- [ ] **Step 5: Commit** `feat: add page index and pages domain API`.

---

### Task 5: Commands, startup wiring and frontend data layer

**Files:**
- Create: `src-tauri/src/domain/pages/commands.rs`, `src/domain/pages/apis/pages.dto.ts`, `src/domain/pages/apis/pages.ts`, `src/domain/pages/queries/pages.tsx`, `src/domain/pages/components/.gitkeep`, `src/domain/pages/store/.gitkeep`
- Modify: `src-tauri/src/app/state.rs`, `src-tauri/src/lib.rs`

**Interfaces:**
- Consumes: Task 4 API.
- Produces:

```rust
// app/state.rs
pub struct AppState { pub db: Mutex<Connection>, pub notes_dir: PathBuf }
```

`lib.rs` setup, before `manage`: `notes_dir = app_data_dir()/notes`; `pages::store::init(&notes_dir)?`; `pages::reindex(&conn, &notes_dir)?`.

Commands (each locks the DB inside one expression and calls the domain API; register all in `generate_handler!`):

| Command | Args (TS, camelCase) | Returns |
| ------- | -------------------- | ------- |
| `list_pages` | — | `PageMeta[]` |
| `get_page` | `{ id }` | `Page` |
| `create_page` | `{ parentId: string \| null }` | `Page` |
| `rename_page` | `{ id, title }` | `PageMeta` |
| `set_page_icon` | `{ id, icon: string \| null }` | `PageMeta` |
| `save_page_content` | `{ id, content }` | `PageMeta` |
| `move_page` | `{ id, parentId: string \| null, beforeId: string \| null }` | `PageMeta` |

```ts
// pages.dto.ts — mirrors the serde output
export type PageKind = 'page' | 'database';
export interface PageMeta {
  id: string; parentId: string | null; title: string; icon: string | null; kind: PageKind;
  position: number; createdAt: number; updatedAt: number; trashedAt: number | null;
}
export interface Page extends PageMeta { content: unknown[] }

// queries/pages.tsx
export const PAGES_QUERY_KEY = ['pages', 'list'];
export const pageQueryKey = (id: string) => ['pages', 'detail', id];
export function usePages(): { pages: PageMeta[]; isLoading: boolean };
export function usePage(id: string): { page?: Page; isLoading: boolean; error: AppError | null };
export function usePageCreate(handle?): { createPage: (parentId: string | null) => void; isLoading };
export function usePageRename(handle?): { renamePage: (v: { id: string; title: string }) => void; isLoading };
export function usePageIconUpdate(handle?): { updatePageIcon: (v: { id: string; icon: string | null }) => void; isLoading };
export function usePageContentSave(handle?): { savePageContent: (v: { id: string; content: unknown[] }) => void; isLoading };
export function usePageMove(handle?): { movePage: (v: { id: string; parentId: string | null; beforeId: string | null }) => void; isLoading };
```

Cache rules: a mutation that returns a `PageMeta` patches that entry inside `PAGES_QUERY_KEY` with `setQueryData`; `create` and `move` invalidate `PAGES_QUERY_KEY`. `usePage` uses `staleTime: Infinity` and `gcTime: 0` so the editor always loads the file fresh when a tab opens and is never refetched under the user's cursor. `savePageContent` does not write into the detail cache.

- [ ] **Step 1: Implement** `commands.rs`, the `AppState` field and the `lib.rs` wiring.
- [ ] **Step 2: Implement** the DTOs, `apis/pages.ts` (one `call()` per command) and the hooks, following `src/domain/settings/queries/settings.tsx`.
- [ ] **Step 3: Verify.** Five checks pass. In `yarn tauri dev`, the webview devtools console shows that `window.__TAURI_INTERNALS__.invoke('create_page', { parentId: null })` returns a page and a file appears in `~/Library/Application Support/com.bobpark.damda/notes/pages/`. Restart the app: `list_pages` still returns it.
- [ ] **Step 4: Commit** `feat: expose page commands and query hooks`.

---

### Task 6: Pure frontend logic — tree, tabs, outline

**Files:**
- Create: `src/utils/pageTree.ts`, `src/utils/pageTree.test.ts`, `src/utils/tabs.ts`, `src/utils/tabs.test.ts`, `src/utils/outline.ts`, `src/utils/outline.test.ts`

Files under test may import `@/…` only with `import type`; tests import relatively with the `.ts` extension.

**Interfaces — Produces:**

```ts
// pageTree.ts
export interface TreeNode { page: PageMeta; children: TreeNode[]; depth: number }
/** Children sorted by position. A page whose parent is absent from `pages` becomes a root. */
export function buildTree(pages: PageMeta[]): TreeNode[];
/** Ids of `id`'s ancestors, nearest first. Stops if it meets a cycle. */
export function ancestorIds(pages: PageMeta[], id: string): string[];
export function displayTitle(title: string, untitled: string): string; // '' or whitespace → untitled

// tabs.ts
export interface TabsState { tabs: string[]; activeId?: string } // page ids, left to right
/** Already open → activate it. newTab → append and activate. Otherwise replace the active tab in place. */
export function openTab(state: TabsState, id: string, newTab: boolean): TabsState;
/** Closing the active tab activates its right neighbour, else its left, else nothing. */
export function closeTab(state: TabsState, id: string): TabsState;
/** Drops tabs whose id is not in `existing`; fixes activeId the same way closeTab does. */
export function pruneTabs(state: TabsState, existing: Set<string>): TabsState;

// outline.ts
export interface OutlineItem { id: string; level: 1 | 2 | 3; text: string }
/** Heading blocks in document order, including ones nested in toggles and columns. */
export function buildOutline(blocks: unknown[]): OutlineItem[];
```

- [ ] **Step 1: Write failing tests.** Minimum cases:

```ts
// pageTree.test.ts
test('sorts siblings by position and nests children');
test('a page with a missing parent becomes a root');           // Review Focus 3
test('a parent cycle (a→b→a) yields both pages once, as roots, without looping');
test('displayTitle falls back for empty and whitespace titles');
// tabs.test.ts
test('opening an open page only activates it');
test('opening without newTab replaces the active tab in place');
test('opening with newTab appends');
test('opening into an empty state adds the first tab');
test('closing the active middle tab activates the right neighbour');
test('closing the last tab leaves no active tab');
test('pruneTabs removes missing pages and keeps a valid active tab');
// outline.test.ts
test('collects h1–h3 in order and joins styled text runs');
test('finds headings nested in children');
test('ignores headings with empty text and tolerates non-block values');
```

- [ ] **Step 2: Run** `yarn test` → the new files fail.
- [ ] **Step 3: Implement** the three modules.
- [ ] **Step 4: Run** `yarn test`, `yarn typecheck`, `yarn lint` → pass.
- [ ] **Step 5: Commit** `feat: add page tree, tab and outline logic`.

---

### Task 7: Main window shell — rail, sidebar tree, tabs

Layout C from spec §5.1. The mockups are not in git; the spec text is the reference. This task builds the frame with a placeholder where the editor goes.

**Files:**
- Create: `src/domain/pages/store/pages.state.ts`, `src/domain/pages/store/slice.ts`, `src/domain/pages/components/PageTree.tsx`, `src/domain/pages/components/PageTreeRow.tsx`, `src/domain/pages/components/TabBar.tsx`, `src/app/_components/Rail.tsx`, `src/app/_components/Sidebar.tsx`, `src/app/_components/SyncStatusRow.tsx`
- Modify: `src/app/App.tsx`, `src/shared/store/rootStore.ts`, `src/shared/i18n/en.ts`, `src/shared/i18n/ko.ts`, `src/app/globals.css` (only if a new token is needed)
- Delete: `src/domain/settings/components/Greeting.tsx` and its `get_greeting` usage on the frontend (the Rust command stays; note it as a follow-up)

**Interfaces:**
- Consumes: Task 5 hooks; Task 6 `buildTree`, `displayTitle`, `openTab`, `closeTab`, `pruneTabs`.
- Produces:

```ts
// pages.state.ts
export interface PagesState {
  tabs: string[];
  activeTabId?: string;
  expandedIds: string[];
  sidebarCollapsed: boolean;
  outlineCollapsed: boolean;
  openPage: (id: string, newTab?: boolean) => void;
  closeTab: (id: string) => void;
  pruneTabs: (existing: string[]) => void;
  toggleExpanded: (id: string) => void;
  toggleSidebar: () => void;
  toggleOutline: () => void;
}
```

The slice loads its initial `tabs`, `activeTabId`, `expandedIds` and the two `collapsed` flags from `localStorage['damda.workspace']` and writes them back on every change, each access wrapped in `try/catch`. Action types are `pages/<action>`.

Behaviour:
- **Rail** (44px): Pages (toggles the sidebar), Settings at the bottom (calls the existing `open_settings` wrapper). Icon-only buttons carry `aria-label`. Search and Trash icons arrive with Plan 2; do not render disabled placeholders.
- **Sidebar** (210px, hidden when collapsed): a "New page" button, the tree, and `SyncStatusRow` pinned to the bottom. In this plan the row always shows the gray dot and `t.sync.localOnly`; Plan 4 makes it live. When the sidebar is collapsed, the rail shows the dot alone above Settings.
- **PageTree**: `role="tree"`, rows `role="treeitem"` with `aria-expanded`, indented by `depth`. Click opens in the current tab; ⌘-click opens a new tab. A chevron toggles expansion; a `+` on hover creates a child, expands the parent and opens the child. Arrow keys move focus, Enter opens. Empty tree → `t.pages.empty` and the New page button.
- **Drag to move**: HTML5 drag and drop on rows. Dropping on the upper or lower third of a row places the page before or after it; the middle third makes it a child. A drop that the server rejects (own descendant) surfaces through the standard error banner. Keyboard users get "Move up / Move down / Indent / Outdent" in a row menu, which call the same `movePage`.
- **TabBar**: `role="tablist"`; each tab shows icon + `displayTitle`, a close button (`aria-label`), middle-click closes. A `+` at the end creates a top-level page in a new tab. `⌘W` closes the active tab, `⌘N` creates a page. With no tab open, the main area shows `t.pages.nothingOpen`.
- After `usePages` loads, call `pruneTabs` so restored tabs for deleted pages disappear. If the active page's ancestors are collapsed, expand them.
- `<ErrorAlert />` sits at the top of the main area.

i18n keys to add (both files): `pages.untitled` ("Untitled" / "제목 없음"), `pages.newPage`, `pages.newSubpage`, `pages.empty`, `pages.nothingOpen`, `pages.closeTab`, `pages.moveUp`, `pages.moveDown`, `pages.indent`, `pages.outdent`, `nav.pages`, `nav.settings`, `nav.toggleSidebar`, `sync.localOnly` ("Saved on this Mac only" / "로컬에만 저장 중").

- [ ] **Step 1: Read** `docs/design/kraken-design.md`, `docs/agents/design.md`, `docs/agents/conventions/react-sections.md`, `docs/agents/libs/tailwind-daisyui.md`.
- [ ] **Step 2: Implement** the slice and register it in `rootStore.ts` (`BoundState = ErrorState & PagesState`).
- [ ] **Step 3: Implement** the components and the new `App.tsx` layout. Semantic classes only; section comments in the fixed order.
- [ ] **Step 4: Verify in the running app**, light and dark, ko and en: create nested pages; open by click and ⌘-click; close tabs; drag a page before, after and into another; try to drag a page into its own child and see the error banner; quit and relaunch, tabs and expansion are restored; resize down to 800×500 with nothing overlapping.
- [ ] **Step 5: Five checks pass. Commit** `feat: add main window shell with page tree and tabs`.

---

### Task 8: Block editor with autosave

**Files:**
- Create: `src/domain/pages/components/PageEditor.tsx`, `src/domain/pages/components/PageTitle.tsx`, `src/domain/pages/components/editorSchema.ts`, `src/shared/hooks/useAutosave.tsx`
- Modify: `package.json` (dependencies below — **ask the user first**), `src/app/App.tsx`, `src/app/globals.css`, `src/shared/i18n/en.ts`, `src/shared/i18n/ko.ts`

Dependencies (all `0.57.x`, plus the peers `@blocknote/mantine` requires): `@blocknote/core`, `@blocknote/react`, `@blocknote/mantine`, `@blocknote/code-block`, `@blocknote/xl-multi-column` (GPL-3.0, accepted in the spec), `@mantine/core`, `@mantine/hooks`. Before writing code, read the current BlockNote docs for: editor setup, `useEditorChange`, code-block highlighting, multi-column setup, paste handling, localization, theming (`npx ctx7@latest docs /typecellos/blocknote "<topic>"`).

**Interfaces:**
- Consumes: Task 5 `usePage`, `usePageRename`, `usePageContentSave`, `usePageIconUpdate`; Task 7 `activeTabId`, `closeTab`.
- Produces:

```ts
// editorSchema.ts
export const schema; // default blocks + highlighted code block + multi-column blocks
export type DamdaEditor = typeof schema.BlockNoteEditor;

// useAutosave.tsx
/** Calls `save(value)` `delayMs` after the last `schedule(value)`. `flush()` saves a pending value now. */
export default function useAutosave<T>(save: (value: T) => void, delayMs: number):
  { schedule: (value: T) => void; flush: () => void };

// PageEditor.tsx
export default function PageEditor(props: { pageId: string }): React.JSX.Element;
```

Behaviour:
- `App.tsx` renders `<PageEditor key={activeTabId} pageId={activeTabId} />` so switching tabs remounts the editor with the right document.
- **Loading**: `usePage(pageId)`. While loading show nothing (no spinner flash). On `NOT_FOUND`, close the tab. Create the editor only once the page has loaded, with `initialContent` = `page.content`, or undefined when it is an empty array.
- **Saving**: content changes call `schedule(editor.document)` with a 1000 ms delay. `flush()` runs on unmount (tab switch or close), on window `blur`, and on `visibilitychange` to hidden. There is no save button.
- **Title**: `PageTitle` is a borderless input above the editor, placeholder `t.pages.untitled`, saved through `usePageRename` with the same 1000 ms autosave and flush rules. Enter moves focus into the first block. The tab and tree labels follow the cache update.
- **Icon**: clicking the icon slot opens a small emoji input; clearing it removes the icon. No image icons or covers in this plan.
- **Markdown paste**: pasting markdown text creates blocks (`# H1` → heading, fenced code → code block with its language, lists nested). Pasting inside a code block inserts plain text. Use BlockNote's paste handler options; do not write a markdown parser.
- **Code blocks**: syntax highlighting through `@blocknote/code-block`, language picker, and a copy button (`t.editor.copy` / `t.editor.copied`).
- **Language**: pass BlockNote's built-in `ko` or `en` dictionary according to the resolved app locale.
- **Theme**: pass the resolved app theme (`light` | `dark`) to `BlockNoteView`. In `globals.css`, map BlockNote's `.bn-root` theme variables to the existing tokens (`--color-base-100`, `--color-base-content`, `--color-muted`, `--color-base-300`, `--color-primary`, radius 12px), separately for `[data-color-scheme='light']` and `[data-color-scheme='dark']`. Font: the app's `--font-sans`; do not import BlockNote's Inter font. Editor text is 15px for reading comfort; chrome stays 13px.
- `body` has `user-select: none`; restore `user-select: text` inside the editor and the title.

- [ ] **Step 1: Ask the user** to approve the dependency list above with the exact versions `yarn` resolves.
- [ ] **Step 2: Install** through mise (`yarn add …`) and confirm `yarn.lock` changed only for these packages.
- [ ] **Step 3: Implement** `editorSchema.ts`, `useAutosave.tsx`, `PageTitle.tsx`, `PageEditor.tsx`, and the CSS mapping.
- [ ] **Step 4: Verify in the running app**, light and dark, ko and en:
  - Type, wait two seconds, quit with ⌘Q, relaunch: the text is there.
  - Type and press ⌘Q within half a second: the text is there (Review Focus 5). If it is not, add a flush in the Rust `CloseRequested` / exit path before hiding or quitting, and re-test.
  - Paste the body of a real Tips note as markdown (headings, nested lists, a 300-line YAML block): structure is right, and typing inside the long block stays responsive.
  - `/` menu, drag handle, toggle, checklist, table, two-column layout, text and background colors all work and survive a relaunch.
  - Open the page file on disk: valid pretty-printed JSON; no `*.tmp` left behind.
- [ ] **Step 5: Five checks pass. Commit** `feat: add block editor with autosave`.

---

### Task 9: Outline panel

**Files:**
- Create: `src/domain/pages/components/OutlinePanel.tsx`
- Modify: `src/domain/pages/components/PageEditor.tsx`, `src/shared/i18n/en.ts`, `src/shared/i18n/ko.ts`

**Interfaces:**
- Consumes: Task 6 `buildOutline`; Task 7 `outlineCollapsed`, `toggleOutline`; Task 8 editor instance.

Behaviour:
- A 170px panel right of the editor listing `buildOutline(editor.document)`, indented by level, updated on every editor change.
- Clicking an item scrolls its block into view and puts the cursor there.
- The heading nearest the top of the viewport is marked `aria-current="true"` and styled `text-primary`.
- No headings → `t.outline.empty`. A toggle button in the tab bar's right end collapses the panel (`aria-label` `t.outline.toggle`, `aria-pressed`). Below 1000px window width the panel hides itself.
- i18n: `outline.title` ("Outline" / "목차"), `outline.empty`, `outline.toggle`.

- [ ] **Step 1: Implement.**
- [ ] **Step 2: Verify in the running app** with a long page: clicking items scrolls, the current item follows scrolling, collapse state survives a relaunch, light/dark and ko/en look right.
- [ ] **Step 3: Five checks pass. Commit** `feat: add outline panel`.

---

### Task 10: Docs, UI scenarios, branch wrap-up

**Files:**
- Modify: `docs/agents/architecture.md` (request path, `AppState`, startup step for `notes_dir` + reindex, windows table), `docs/agents/structure.md` (the `pages` domain, `store.rs`, `src/app/_components/`), `docs/agents/conventions/rust-modules.md` (the `store.rs` row), `docs/agents/conventions/error-handling.md` (`NOT_FOUND`), `docs/agents/tech-stack.md` (BlockNote, uuid), `docs/agents/overview.md` (what the app is now), `docs/development.md` (data folder, notes folder)
- Create: `docs/ui-scenarios/08-pages.md` (create / nest / move / tabs / relaunch), `docs/ui-scenarios/09-editor.md` (type, markdown paste, autosave across quit)

- [ ] **Step 1: Update the docs** listed above so they describe the code as it now is.
- [ ] **Step 2: Merge `origin/develop`** into the branch (it carries the `0.0.2` bump commit); resolve conflicts in the version-bearing files by keeping `develop`'s version numbers and this branch's names.
- [ ] **Step 3: Run the five checks** and paste their output in the task report.
- [ ] **Step 4: Run the `better-interface` skill** on the screens this branch changed (`AGENTS.md` → "Before finishing a branch"). Fix `HIGH` findings that do not change the design; ask the user about any that do; list the rest.
- [ ] **Step 5: Commit** `docs: describe the pages domain and main window`, then follow `superpowers:finishing-a-development-branch`. The PR targets `develop` with a `[minor]` title.

## Follow-ups noted, not done here

- The `greeting` setting, `get_greeting` command and its seed row are template leftovers; remove in a `refactor:` PR.
- Windows release scripts (`scripts/*.ps1`) are unused on a Mac-only app; delete only with the user's approval.
