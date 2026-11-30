# Damda Notes App — Plan 5: Notion Import Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Bring pages and databases from a Notion workspace into Damda through the Notion API, keeping structure, and saying plainly what could not be moved.

**Architecture:** A new `notion` domain. `convert.rs` is pure: Notion JSON (blocks, rich text, property schema and values, views) in, Damda JSON out, plus notes about what was approximated. `mod.rs` walks the chosen pages and databases through a small `Api` trait (get / post / download) and writes pages with one new `pages::import` call; the real HTTP client is an adapter in the app layer, so the walk is tested against canned JSON without a network. A Damda page keeps the id of the Notion page it came from, so links between pages need no mapping and a second import updates in place. A new Settings tab drives it and shows progress and the result.

**Tech Stack:** as Plans 1–4. No new dependency (`reqwest` is already there). Notion API version `2026-03-11` (data sources, views).

**Spec:** [`docs/superpowers/specs/2026-11-30-notes-app-design.md`](../specs/2026-11-30-notes-app-design.md) §5.8, §4.2, §1 ("사용자의 실제 Notion 사용 방식"). Earlier plans' Global Constraints still apply.

## Checked against the docs (2026-11-30)

- `POST /v1/search` returns pages and **data sources** (`filter.value`: `page` | `data_source`). A data source has `parent.database_id` and `database_parent` (the parent of its database).
- `GET /v1/views?database_id=…` lists a database's views (ids only); `GET /v1/views/{id}` returns `name`, `type`, filter, sorts and layout configuration. So **views are imported** (spec §5.8's open question). The exact field names inside a view could not be exercised without a token: anything in a view that is not understood is skipped and reported, and the database always gets at least a default table.
- Rows: `POST /v1/data_sources/{id}/query` (paginated). Blocks: `GET /v1/blocks/{id}/children` (paginated, recursive on `has_children`).

## Global Constraints

- All work stays on `feature/notes-app`. No push, no PR. No new dependency.
- **The token is never stored**: not in settings, not in a file, not in a log line. It lives in the import tab's state and in the running import.
- **Nothing is dropped silently.** A block, property or view setting without an equivalent is moved as text where it has text, and listed in the result with the page it was on.
- **A page edited in Damda since its import is not overwritten** unless the user ticked "overwrite pages I changed here"; it is listed as skipped.
- Files hosted by Notion are downloaded during the import (their URLs expire) and stored as attachments. Only `https` URLs to public hosts are fetched (`bookmarks::is_public_target`); the attachment size limit applies; a file that cannot be stored is reported and its block keeps the name.
- Rate limit: at most 3 requests a second; on `429` wait `Retry-After` and retry (five times).
- Domain core never imports `tauri`. No `null` in TS types. Text only in i18n; colors only as tokens.
- Not verifiable here: a run against the real API (it needs the user's token). Fixtures are written from the documented shapes; the final message says so.

## Review Focus

1. A second import of the same selection: no duplicate pages; pages edited in Damda are kept and reported; unchanged ones are refreshed. → Task 3.
2. The import is cancelled or the network drops half-way: pages written so far are complete and valid, nothing half-written, the result says where it stopped; running it again finishes. → Task 3.
3. Unknown or new Notion block / property / view types (the API grows): text is kept, the item is reported, the import goes on. → Tasks 1–2.
4. A Notion-hosted image whose download fails or is too large: the page is still imported, the image is reported, no dangling `attachment://` reference. → Task 3.
5. Links and mentions to pages outside the selection: kept as links that say the page is missing, never pointing at a wrong page. → Task 1.

---

### Task 1: Blocks and rich text

**Files:** Create `src-tauri/src/domain/notion/{mod.rs,convert.rs}`; modify `src-tauri/src/domain/mod.rs`.

```rust
pub struct Notes(pub Vec<String>);                       // what was approximated, e.g. "equation → text"
pub fn inline(rich_text: &Value) -> Value;               // BlockNote inline content
pub fn plain(rich_text: &Value) -> String;
/// One Notion block → zero or more BlockNote blocks. `children` are its already-converted children.
/// `file_url` blocks (image, file, video, audio, pdf) come back with the Notion URL; the walk swaps it for an attachment.
pub fn block(block: &Value, children: Vec<Value>, notes: &mut Notes) -> Vec<Value>;
pub fn page_id_of_link(href: &str) -> Option<String>;    // notion.so URL or "/<32 hex>" → hyphenated uuid
```

Mapping (Notion → Damda): `paragraph`; `heading_1..3` (+`isToggleable`) → `heading` level 1–3 (`heading_4` → 3); `bulleted_list_item` / `numbered_list_item` / `to_do` / `toggle` → `bulletListItem` / `numberedListItem` / `checkListItem{checked}` / `toggleListItem`; `quote`; `divider`; `code` → `codeBlock{language}` (`plain text`→`text`, `shell`→`bash`, `c++`→`cpp`, `c#`→`csharp`, lowercased otherwise; plain text content); `callout` → `callout{emoji,color}` (color by Notion color family, default yellow); `image`/`file`/`pdf`/`video`/`audio` → `image`/`file`/`file`/`video`/`audio` with `url`, `name`, `caption`; `bookmark`/`embed`/`link_preview` → `bookmark{url}`; `table_of_contents` → `toc`; `column_list`/`column` → `columnList`/`column`; `table`+`table_row` → `table` (`tableContent`); `child_page` / `link_to_page` → `subPage{pageId}`; `child_database` → `database{pageId}`; `synced_block` → its children; `equation` → paragraph with the expression in code style (noted); anything else → a paragraph with whatever `rich_text` it has (noted by type). Rich text: bold, italic, strikethrough, underline, code, `color` (`red` → `textColor`, `red_background` → `backgroundColor`), links (a Notion page link → `damda://page/<id>`), page / database mentions → page links, other mentions and equations → their plain text.

- [ ] Tests (one per family, from literal JSON): `paragraph_with_every_annotation_and_a_link`, `headings_lists_todo_toggle_keep_their_children`, `code_block_maps_languages_and_keeps_text_verbatim`, `callout_bookmark_toc_divider_quote`, `columns_and_tables`, `subpage_database_and_link_blocks_point_at_the_notion_id`, `page_links_and_mentions_become_page_links` (Review Focus 5: the id is the Notion id, nothing else), `an_unknown_block_keeps_its_text_and_is_noted` (Review Focus 3), `synced_block_is_replaced_by_its_children`. Fail, implement, pass. Commit `feat: convert Notion blocks and rich text`.

### Task 2: Databases — schema, values, views

**Files:** modify `convert.rs`.

```rust
/// Data source schema → Damda properties (always starts with `{id:"title",type:"title"}`).
pub fn properties(schema: &Value, notes: &mut Notes) -> Vec<Value>;
/// A row's Notion property values → Damda `properties` map (property id → value) and the title.
pub fn row(page: &Value, defs: &[Value], notes: &mut Notes) -> (String, serde_json::Map<String, Value>);
/// A Notion view → a Damda view, or None for a type Damda has no view for (noted).
pub fn view(view: &Value, defs: &[Value], notes: &mut Notes) -> Option<Value>;
pub fn millis(iso: &str) -> Option<i64>;                 // "2020-03-17T19:10:04.968Z" → unix ms, no chrono
```

Types: `title`; `rich_text`/`number`/`email`/`phone_number`/`people` (names)/`created_by`/`last_edited_by`/`unique_id` → `text`; `date`/`created_time`/`last_edited_time` → `date` (`YYYY-MM-DD`, end kept); `select`/`status` → `select` with options (Notion option id and color; `default` → `gray`); `multi_select` → `multiSelect`; `checkbox`; `url`; `relation`/`formula`/`rollup`/`files`/anything else → `text` with the value as text (noted once per property). Views: `table`→`table`, `list`→`list`, `board`→`board` (+`groupBy` when the group property is a select), `gallery`/`calendar`/`timeline`/… → a `table` with the same name (noted); filters and sorts are translated when they are a flat `and` of conditions with an operator Damda has, otherwise left out and noted; no view at all → one default table.

- [ ] Tests: `schema_maps_every_supported_type_and_notes_the_rest`, `status_becomes_a_select_with_its_options`, `row_values_by_type` (date range, people names, empty values absent), `created_and_edited_times_parse_to_millis`, `table_list_board_views_with_filter_sort_group`, `an_unsupported_view_or_filter_is_noted_not_fatal`. Commit `feat: convert Notion database schemas, rows and views`.

### Task 3: The walk

**Files:** modify `notion/mod.rs`, `src-tauri/src/domain/pages/mod.rs` (new `import`).

```rust
// pages
pub struct Imported { pub id: String, pub parent_id: Option<String>, pub title: String, pub icon: Option<String>, pub kind: PageKind,
    pub created_at: i64, pub updated_at: i64, pub database: Option<Value>, pub properties: Map<String, Value>, pub content: Value,
    pub extra: Map<String, Value> }
/// Writes the page whole (one file write) under `id`, new or existing, and indexes it. A new page goes last among its siblings.
pub fn import(conn: &Connection, notes: &Path, ws_id: &str, page: Imported) -> AppResult<PageMeta>;

// notion
pub trait Api { fn get(&self, path: &str) -> AppResult<Value>; fn post(&self, path: &str, body: &Value) -> AppResult<Value>; fn download(&self, url: &str) -> AppResult<Vec<u8>>; }
pub struct Root { pub id: String, pub kind: RootKind /* Page | Database */, pub title: String, pub icon: Option<String> }
pub fn roots(api: &dyn Api) -> AppResult<Vec<Root>>;     // search, all pages; keeps what has no parent among the results
pub struct Options { pub workspace_id: String, pub roots: Vec<Root>, pub overwrite_edited: bool }
pub struct Report { pub pages: u32, pub skipped: Vec<Item>, pub notes: Vec<Item>, pub cancelled: bool, pub error: Option<String> }  // Item { page: String /* title */, text: String }
pub fn run(api: &dyn Api, db: &Mutex<Connection>, notes: &Path, options: &Options, cancel: &AtomicBool, progress: &dyn Fn(u32, &str)) -> Report;
```

A page's `extra` carries `notion: { id, editedAt, importedAt }` where `importedAt` is the `updatedAt` written by the import: a page whose `updatedAt` no longer equals it was edited in Damda. Content is converted and files are stored before the page is written, so a page file is always whole. An id that already exists in another workspace is skipped and reported. An API error on one page is reported and the walk goes on; three in a row stop it (`error`).

- [ ] Tests with a `FakeApi` (a map path → JSON): `imports_a_page_tree_with_subpages_and_content`, `imports_a_database_with_rows_views_and_row_content`, `an_inline_database_becomes_a_block_and_a_child_database`, `a_second_import_updates_in_place` (Focus 1), `a_page_edited_here_is_skipped_unless_overwrite` (Focus 1), `cancel_stops_between_pages_and_leaves_whole_files` (Focus 2), `a_failed_or_oversized_download_is_reported_and_leaves_no_reference` (Focus 4), `one_failing_page_does_not_stop_the_rest`, `roots_are_the_results_without_a_parent_in_the_results`, plus `pages::import` tests (`creates_last_among_siblings`, `replaces_an_existing_page_and_keeps_its_position`). Commit `feat: import pages and databases from Notion`.

### Task 4: HTTP, commands, the import tab

**Files:** Create `src-tauri/src/app/notion_http.rs` (the `Api` over `reqwest`: bearer token, `Notion-Version`, pacing, `429` retry, download with size cap and public-host check), `src-tauri/src/domain/notion/commands.rs`, `src/domain/notion/{apis,queries}/*`, `src/app/settings/_components/ImportSection.tsx`; modify `lib.rs`, `Tabs.tsx`, `SettingsApp.tsx`, i18n.

Commands: `notion_roots(token)`; `notion_import(token, workspaceId, roots, overwriteEdited)` (starts a thread; emits `import://progress { pages, current }` and `import://done Report`, then `storage://changed` so open windows refetch); `notion_cancel()`. One import at a time.

Tab ("가져오기" / "Import"): how to make an integration token (three short steps), the token field (password type), "Find pages"; then a checklist of roots with their kind, a workspace picker, the overwrite checkbox, "Import"; while running, a count, the current title and "Cancel"; at the end, the numbers and the two lists (skipped, approximated). Built from `SettingRow` / `Button` like the other tabs.

- [ ] Five checks; in the app: the tab renders in light/dark and ko/en, an invalid token shows the error. Commit `feat: import from Notion in the settings window`.

### Task 5: Docs and review

- [ ] `docs/agents/{architecture,overview,configuration}.md`, `docs/ui-scenarios/16-notion-import.md`, a user-facing how-to in `docs/notion-import.md` (Korean). Whole-plan code review with this Review Focus and `better-interface` on the import tab. Fix Critical / Important / `HIGH`; report the rest. Commit `docs: describe the Notion import`. Do not push.
