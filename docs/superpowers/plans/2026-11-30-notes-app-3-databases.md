# Damda Notes App — Plan 3: Databases Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Add simple databases: a page whose subpages are rows with typed properties, shown as a table, a list or a board, with filter, sort and grouping, usable as a full page or inline in another page.

**Architecture:** A database is a page of kind `database`; its file carries the property definitions and the views (`database`), and each row is an ordinary child page whose file carries its values (`properties`). Rust stores and indexes both as validated JSON and stays ignorant of their meaning; all view logic (filter, sort, group, cell text, editing the definition) is pure TypeScript in `src/utils/database.ts`, so it is unit-tested without a DOM. Rows come from the page list the frontend already has.

**Tech Stack:** as Plans 1–2. No new dependency. Board drag uses HTML5 drag and drop, like the page tree.

**Spec:** [`docs/superpowers/specs/2026-11-30-notes-app-design.md`](../specs/2026-11-30-notes-app-design.md) §5.2 (database pages, properties, views, tags as a built-in property, the inline database), §5.7 (table, list, board, filter, sort, several views), §5.1 (rows are not shown in the sidebar tree; a row page shows its properties under the title). Earlier plans: [1](./2026-11-30-notes-app-1-foundation.md), [2](./2026-11-30-notes-app-2-page-tools.md); their Global Constraints still apply.

## Global Constraints

- All work stays on `feature/notes-app`. No push, no PR without being asked. No new dependency.
- No relations, formulas, rollups, calendar, timeline, gallery or chart views (spec non-goals).
- Property types: `title`, `text`, `date` (a day, or a start–end range), `select`, `multiSelect`, `checkbox`, `url`, `tags` (the page's own tags; built in, one per database, cannot be deleted). Option colors are the tag color names.
- A database or row file written by another version must survive: unknown property types, view types, filter operators and fields are kept on rewrite and shown as plain text or ignored, never dropped.
- Nothing is deleted from disk except through the trash. Deleting a property removes its definition; the values stay in the row files.
- Colors only in `globals.css`; text only in `src/shared/i18n/{en,ko}.ts`; no `null` in TS types.
- **No synthetic keyboard or mouse input is sent to the machine unless Damda is the frontmost app**, and never global keystrokes. What cannot be checked that way is reported as unverified.
- Each task ends with the five checks green.

## Review Focus

1. A row whose value does not fit its property (a string where a date is expected, an option id that no longer exists, a property deleted from the definition): the views must render it as empty or plain text, never throw. → Task 2.
2. A view that filters, sorts or groups by a property that was deleted or changed type: it must show all rows / ignore that rule, not show nothing. → Task 2.
3. Two edits to the same row in quick succession (typing in a cell, then toggling a checkbox): the later write must not undo the earlier one. → Task 1 (per-property merge in Rust).
4. A database with a few hundred rows: typing in the filter box and dragging a board card must stay responsive. → Task 3 / 4 (memoised view rows; manual check).
5. Dates across time zones and Korean sorting: a date is a calendar day (`YYYY-MM-DD`), compared as text; text sorts with `Intl.Collator` for the app locale. → Task 2.

---

### Task 1: Database and row data in Rust

**Files:**
- Create: `src-tauri/src/shared/migrations/0006_databases.sql`
- Modify: `src-tauri/src/domain/pages/{model.rs,mod.rs,repository.rs,commands.rs}`, `src-tauri/src/domain/search/mod.rs`, `src-tauri/src/shared/db.rs`, `src-tauri/src/lib.rs`

```sql
ALTER TABLE pages ADD COLUMN properties TEXT;   -- a row's values as JSON, NULL when it has none
```

**Interfaces — Produces:**

```rust
// Page gains (both #[serde(default, skip_serializing_if = …)]):
pub database: Option<serde_json::Value>,   // { "properties": [...], "views": [...] }, only on kind = database
pub properties: serde_json::Map<String, serde_json::Value>,   // property id → value, on rows
// PageMeta gains: pub properties: Map<String, Value>  (from the index column)

pub fn create_database(conn, notes, ws_id: &str, parent_id: Option<&str>, database: Value) -> AppResult<Page>;  // kind Database
pub fn set_database(conn, notes, id: &str, database: Value) -> AppResult<Page>;      // InvalidInput unless the page is a database
/// Merges: keys in `patch` replace the stored values, a JSON null removes the key, other keys are untouched.
pub fn patch_properties(conn, notes, id: &str, patch: Map<String, Value>) -> AppResult<PageMeta>;
```

Validation (all `InvalidInput`): `database` must be an object whose `properties` and `views` are arrays of objects each with a string `id`; at most 200 properties and 50 views; the serialized definition at most 256 KB. A property value at most 16 KB serialized; at most 200 keys per row. Nothing else is interpreted.

Commands: `create_database { workspaceId, parentId?, database }`, `set_database { id, database }`, `patch_page_properties { id, patch }`. Search: a row's property values (strings, and strings inside arrays/objects) are appended to its indexed body.

- [ ] **Step 1: Write failing tests:**

```rust
#[test] fn create_database_makes_a_database_page_with_its_definition()
#[test] fn set_database_replaces_the_definition_and_rejects_plain_pages_and_bad_shapes()
#[test] fn patch_properties_merges_and_null_removes()                     // Review Focus 3: patch {a}, then {b} → both present
#[test] fn properties_reach_the_index_and_survive_reindex()               // list() rows carry properties
#[test] fn unknown_fields_inside_the_definition_survive()                 // a property with type "formula" and extra keys
#[test] fn oversized_definitions_and_values_are_rejected()
#[test] fn a_row_is_found_by_a_property_value()                           // search
// shared/db.rs
#[test] fn migration_6_adds_the_properties_column()
```

- [ ] **Step 2–4:** run (fail), implement, run (pass), layering grep empty.
- [ ] **Step 5: Commit** `feat: store database definitions and row properties`.

---

### Task 2: Database logic in TypeScript

**Files:**
- Create: `src/utils/database.ts`, `src/utils/database.test.ts`
- Modify: `src/domain/pages/apis/pages.dto.ts` (types below), `src/domain/pages/apis/pages.ts`, `src/domain/pages/queries/pages.tsx`

**Interfaces — Produces:**

```ts
export type PropertyType = 'title' | 'text' | 'date' | 'select' | 'multiSelect' | 'checkbox' | 'url' | 'tags';
export interface SelectOption { id: string; name: string; color: string }
export interface PropertyDef { id: string; name: string; type: PropertyType | (string & {}); options?: SelectOption[] }
export type FilterOp = 'contains' | 'notContains' | 'is' | 'isNot' | 'isEmpty' | 'isNotEmpty' | 'before' | 'after' | 'checked' | 'unchecked';
export interface Filter { propertyId: string; op: FilterOp | (string & {}); value?: string }
export interface Sort { propertyId: string; direction: 'asc' | 'desc' }
export interface ViewDef { id: string; name: string; type: 'table' | 'list' | 'board' | (string & {}); visible: string[];
                           filters: Filter[]; sorts: Sort[]; groupBy?: string; widths?: Record<string, number> }
export interface DatabaseDef { properties: PropertyDef[]; views: ViewDef[] }
export interface DateValue { start: string; end?: string }             // YYYY-MM-DD

export function defaultDatabase(names: { title: string; tags: string; view: string }, newId: () => string): DatabaseDef;
/** Tolerant read of whatever the file holds: missing arrays become [], entries without an id are dropped, the rest is kept as is. */
export function readDatabase(raw: unknown): DatabaseDef;
/** The value a cell shows and edits, normalised for the property type; anything that does not fit is undefined. */
export function cellValue(row: RowLike, property: PropertyDef): string | boolean | string[] | DateValue | undefined;
export function cellText(row: RowLike, property: PropertyDef, tags: TagLike[]): string;      // for sort, search and plain display
export function applyView(rows: RowLike[], db: DatabaseDef, view: ViewDef, ctx: { tags: TagLike[]; locale: string }): RowLike[];
export interface Group { key: string; label: string; color?: string; rows: RowLike[] }
/** Groups by a select property (one group per option, in option order, then "none"); undefined groupBy or a non-select property → one group. */
export function groupRows(rows: RowLike[], db: DatabaseDef, view: ViewDef, noneLabel: string): Group[];
export function opsFor(type: string): FilterOp[];
// Editing the definition; each returns a new DatabaseDef
export function addProperty(db, type, name, newId): DatabaseDef;
export function updateProperty(db, id, change: Partial<Pick<PropertyDef, 'name' | 'type' | 'options'>>): DatabaseDef;  // title and tags keep their type
export function removeProperty(db, id): DatabaseDef;                 // not title, not tags; also drops it from every view's visible/filters/sorts/groupBy
export function addView(db, type, name, newId): DatabaseDef;
export function updateView(db, id, change: Partial<Omit<ViewDef, 'id'>>): DatabaseDef;
export function removeView(db, id): DatabaseDef;                     // the last view stays
```

`RowLike` = `{ id; title; tags: string[]; properties: Record<string, unknown>; updatedAt; position }`; `TagLike` = `{ id; name }`. Rules: a filter or sort naming a missing property is skipped; an unknown operator matches everything; rows with an empty value sort last in both directions; ties fall back to `position`; `title` reads `row.title`, `tags` reads `row.tags`.

- [ ] **Step 1: Write failing tests** (one behavior each): `readDatabase` on garbage / missing arrays / unknown types kept; `cellValue` per type incl. misfits (Review Focus 1); each filter operator per type; a filter on a deleted property is ignored (Review Focus 2); multi-key sort, empties last, Korean order with `ko`, dates as text (Review Focus 5); `groupRows` option order + none + deleted option id; `removeProperty` cleans the views and refuses title/tags; `updateProperty` keeps title/tags types; `removeView` keeps the last; `defaultDatabase` shape.
- [ ] **Step 2–4:** run (fail), implement, run (pass). DTO: `Page.database?: unknown`, `PageMeta.properties: Record<string, unknown>`; apis `createDatabase`, `setDatabase`, `patchPageProperties`; hooks `useDatabaseCreate`, `useDatabaseUpdate` (updates the detail cache), `usePagePropertiesPatch` (patches the list entry).
- [ ] **Step 5: Commit** `feat: add database view logic`.

---

### Task 3: Database page — table view, properties, filter and sort

**Files:**
- Create: `src/domain/pages/components/database/{DatabaseView.tsx,TableView.tsx,Cell.tsx,PropertyMenu.tsx,ViewToolbar.tsx,SelectEditor.tsx}`
- Modify: `src/app/App.tsx` (a `database` page shows `DatabaseView` in place of the editor), `src/utils/pageTree.ts` + test (`buildTree` leaves out the children of database pages), `PageTree.tsx` ("New database" button), `PageTreeRow.tsx` / `PageIcon.tsx` (database glyph), `Icon.tsx`, i18n, `globals.css` only if a token is missing

Behaviour: title and icon as on a page (`PageTitle`, without tags). A row of view tabs (Task 4 adds more than the first). Toolbar: Filter, Sort, Properties (show/hide, rename, change type, add, delete with `ConfirmDialog`), "New row". `TableView`: a `role="grid"` with a header row; column widths drag-resizable and saved in the view; cells edit in place — text/url: input, saved on blur/Enter through `usePagePropertiesPatch`; date: one or two native date inputs; checkbox: a checkbox; select / multiSelect: `SelectEditor` popover (pick, create, rename, recolor, delete option); tags: the existing `PageTags` picker; title: an input that renames the page, with an "open" button that opens the row in a tab (⌘-click: new tab). Arrow keys move between cells; Enter edits; Escape leaves. Empty database → `database.empty` and the New row button. View rows are memoised on (rows, definition, view, tags).

i18n: `database.*` (new, newRow, empty, properties, addProperty, filter, sort, group, none, open, types.*, ops.*, views.*, deleteProperty…, confirm texts).

- [ ] **Step 1:** failing test in `pageTree.test.ts`: `rows of a database are left out of the tree`. **Step 2:** implement the components. **Step 3:** five checks. **Step 4 (app, only while Damda is frontmost):** create a database, add rows and one property of each type, edit each cell type, hide a column, filter and sort; relaunch. **Step 5: Commit** `feat: add database pages with a table view`.

---

### Task 4: List and board views, several views, grouping

**Files:**
- Create: `src/domain/pages/components/database/{ListView.tsx,BoardView.tsx,ViewTabs.tsx}`
- Modify: `DatabaseView.tsx`, `ViewToolbar.tsx`, i18n

Behaviour: `ViewTabs` is a `tablist`; add (table / list / board), rename, delete (not the last). The active view per database is remembered in the workspace layout (`localStorage`), not in the file. List: one line per row (title + the visible properties as chips/text), optionally grouped. Board: one column per option of the `groupBy` select property plus "none"; a card shows the title and visible properties; dragging a card to another column patches that property; keyboard users change the property from the card's menu ("Move to …"). A board whose `groupBy` is missing asks for a select property to group by.

- [ ] **Step 1:** implement. **Step 2:** five checks. **Step 3 (app):** add a list and a board view, group, drag a card, rename and delete a view; relaunch. **Step 4: Commit** `feat: add list and board views`.

---

### Task 5: Row pages and the inline database block

**Files:**
- Create: `src/domain/pages/components/database/RowProperties.tsx`, `src/domain/pages/components/blocks/DatabaseBlock.tsx`
- Modify: `PageTitle.tsx` / `PageEditor.tsx` (a page whose parent is a database shows `RowProperties` under its tags), `editorSchema.ts`, `blocks/slashItems.tsx`, i18n

Behaviour: `RowProperties` lists every property except title and tags as label + the same `Cell` editor. The `database` block (prop `pageId`, no content) renders `DatabaseView` for that database inside the page, with a header that opens it as a full page; a missing or trashed database shows `pages.linkMissing`. Slash item "Database" creates a database as a child of the current page and inserts the block. Keyboard and paste inside the block must not reach the editor.

- [ ] **Step 1:** implement. **Step 2:** five checks. **Step 3 (app):** open a row, edit its properties, see the table follow; insert an inline database, add a row in it; relaunch. **Step 4: Commit** `feat: add row properties and the inline database block`.

---

### Task 6: Docs, scenarios, review

- [ ] Update `docs/agents/{architecture,structure,overview}.md`; add `docs/ui-scenarios/14-databases.md`.
- [ ] Whole-plan code review (fresh reviewer, this plan's Review Focus) and `better-interface` on the new surfaces (source-only unless the app can be driven safely). Fix Critical / Important / `HIGH` that do not change an approved design; report the rest.
- [ ] Commit `docs: describe databases`. Do not push.
