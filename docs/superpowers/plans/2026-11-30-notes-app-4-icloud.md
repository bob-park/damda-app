# Damda Notes App — Plan 4: iCloud Drive Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Let the notes folder live in iCloud Drive so another Mac sees the same notes, without ever losing or corrupting a note.

**Architecture:** The notes folder is either local (`<app data>/notes`) or `iCloud Drive/Damda` — an ordinary folder that macOS syncs; the app only reads and writes files. A new `storage` domain decides where the folder is, moves notes into iCloud on request, and — on a timer — compares the files with what it last saw to pick up changes made on another Mac. Before an outside change replaces or removes a page it knew, the previous version is kept as a backup; two versions of one page that cannot both win become a conflict the user resolves. Writes that fail because the iCloud folder is unreachable are parked in an outbox in the app data folder and replayed when it returns.

**Tech Stack:** as Plans 1–3. No new dependency (user decisions, 2026-11-30): changes are found by polling, not a file watcher; no macOS API binding.

**Spec:** [`docs/superpowers/specs/2026-11-30-notes-app-design.md`](../specs/2026-11-30-notes-app-design.md) §5.3 (storage, backups before overwrite), §5.4 (sync, conflicts, experiment results), §5.5 (permission, local mode), §5.1 (status row). Earlier plans' Global Constraints still apply.

## User decisions (2026-11-30)

1. Outside changes are detected by checking the folder every few seconds (no `notify` crate).
2. Notes move to iCloud only when the user presses a button in Settings → iCloud; never automatically, never by a prompt at launch.
3. The status row has three states — green (saved in iCloud), gray (this Mac only), red (a conflict or a write problem). No "syncing…" state.
4. If the iCloud folder cannot be written while in iCloud mode, editing continues: saves are parked on this Mac and replayed when the folder is back; the status row is red meanwhile.

## Global Constraints

- All work stays on `feature/notes-app`. No push, no PR without being asked. No new dependency.
- **Nothing is deleted.** Moving to iCloud copies, verifies, switches, and leaves the local folder in place as `notes.before-icloud-<timestamp>`. Backups and conflict copies are removed only by an explicit user action, or by age/count limits stated here (backups: the newest 10 per page, none older than 30 days).
- **Debug builds use `iCloud Drive/Damda Dev`**, release builds `iCloud Drive/Damda`, so development never touches real synced notes.
- Never put SQLite files in the notes folder. The seen-state, backups, conflicts and the outbox live under the app data folder, per Mac.
- A file that is only a placeholder (not downloaded: zero blocks, or a `.<name>.icloud` stub) is never treated as deleted or empty; reading a dataless file is allowed (macOS downloads it) but never on the main thread.
- Domain core never imports `tauri`. Colors only in `globals.css`; text only in i18n; no `null` in TS types.
- No synthetic input is sent to the machine unless Damda is frontmost; never global keystrokes. Automated checks must not press "Move to iCloud" against the developer's real notes: that flow is verified with temporary folders in tests.
- What cannot be verified on one Mac (real conflict copies from iCloud, the access prompt for a GUI-launched build, offline reads) is listed as unverified, not assumed.

## Review Focus

1. The move to iCloud is interrupted (crash, disk full, iCloud unavailable half-way): the app must still open with every note, from the local folder, and a retry must finish the move. → Task 1.
2. Another Mac deletes or rewrites a page while this Mac has it open with unsaved edits: this Mac's edits are saved, the other version is kept as a conflict copy, nothing is dropped. → Task 3.
3. A page file is half-written by iCloud when the poll runs (unparseable JSON, or a temp name): it is skipped this round and picked up later; the index entry and the open editor are not wiped. → Task 2.
4. iCloud's own conflict copies (`<uuid> 2.json`) appear: they are shown as conflicts, never indexed as pages and never deleted automatically. → Task 3.
5. The iCloud folder disappears while typing (signed out, Drive turned off) and comes back later with a newer version of the same page from another Mac: the parked save and the incoming version become a conflict; neither overwrites the other silently. → Task 5.

---

### Task 1: Where the notes live, and moving them to iCloud

**Files:**
- Create: `src-tauri/src/domain/storage/{mod.rs,model.rs,location.rs,commands.rs}`, `src/domain/storage/{apis,queries,components,store}/*`, `src/app/settings/_components/CloudSection.tsx`
- Modify: `src-tauri/src/domain/mod.rs`, `src-tauri/src/app/state.rs` (`notes_dir` becomes `RwLock<PathBuf>` behind `AppState::notes()`), every command that reads it, `src-tauri/src/lib.rs`, `src-tauri/src/domain/settings` (key `storage` = `local` | `icloud`), `src/app/settings/SettingsApp.tsx` + `Tabs.tsx` (a third tab, iCloud), `src/app/_components/SyncStatusRow.tsx`, i18n

**Interfaces — Produces:**

```rust
pub enum Mode { Local, Icloud }                           // stored in settings.storage
pub enum CloudAvailability { Available, NoDrive, NoAccess }   // folder exists & writable / no iCloud Drive folder / exists but a probe write fails
pub struct StorageStatus { pub mode: Mode, pub availability: CloudAvailability, pub path: String, pub problems: u32 }  // camelCase; problems = conflicts + parked writes (0 until Tasks 3/5)

pub fn icloud_root(home: &Path, debug: bool) -> PathBuf;   // ~/Library/Mobile Documents/com~apple~CloudDocs/Damda[ Dev]
pub fn availability(home: &Path) -> CloudAvailability;      // probes by creating and removing a temp file in the CloudDocs folder
/// Copies every file of `from` into `to` (merging: a file that already exists at the destination with other content is
/// kept and the incoming one is written beside it as `<name>.from-this-mac`), fsyncs, verifies sizes, then returns the
/// number of files. Never deletes or moves the source. Re-running continues a partial copy.
pub fn copy_notes(from: &Path, to: &Path) -> AppResult<usize>;
```

Commands: `storage_status`, `move_to_icloud` (copy → verify → set `settings.storage = icloud` → rename the local folder to `notes.before-icloud-<unix seconds>` → swap `AppState::notes()` → reindex → emit `storage://changed`), `open_icloud_settings` (opens System Settings → Apple Account → iCloud via its URL scheme). Startup: mode `icloud` and available → use the iCloud root; mode `icloud` and unavailable → still point at the iCloud root (Task 5 parks writes; until then the index is left as it was and the status is red); mode `local` → as today.

UI: Settings gets an **iCloud** tab: current state in words, the folder path, "Move my notes to iCloud" (with `ConfirmDialog` explaining what happens and that the local copy is kept) when local + available, "Open System Settings" when unavailable. `SyncStatusRow` shows green / gray / red from `storage_status` and opens that tab when pressed; it refreshes on `storage://changed`.

- [ ] **Step 1: Write failing tests** (`tempfile`): `icloud_root_differs_for_debug_and_release`, `availability_reports_no_drive_and_no_access` (a missing folder; a read-only folder), `copy_notes_copies_everything_and_leaves_the_source`, `copy_notes_resumes_a_partial_copy` (Review Focus 1), `copy_notes_keeps_both_when_the_destination_differs`, `mode_round_trips_through_settings_and_defaults_to_local`.
- [ ] **Step 2–4:** fail, implement, pass; layering grep empty.
- [ ] **Step 5:** frontend; five checks; in the app check only that the iCloud tab and the status row render in both themes (do not press the move button).
- [ ] **Step 6: Commit** `feat: choose where notes live and move them to iCloud Drive`.

### Task 2: Seeing changes made elsewhere

**Files:** Create `src-tauri/src/domain/storage/scan.rs`, `src-tauri/src/app/sync.rs`; modify `pages`/`workspaces` reindex entry points, `lib.rs`, `src/domain/pages/queries/pages.tsx`, `PageEditor.tsx`, `DatabaseView.tsx`.

```rust
pub struct Seen { /* path → (len, modified nanos) of every notes file, persisted as <app data>/sync/seen.json */ }
pub enum Change { Added(PathBuf), Modified(PathBuf), Removed(PathBuf) }
/// Compares the folder with `seen`. Skips placeholders, temp names and files that changed within the last second (still being written).
pub fn diff(notes: &Path, seen: &Seen, now: SystemTime) -> AppResult<Vec<Change>>;
```

`app/sync.rs` runs `diff` every 5 s on a thread while a window is visible (and once on window focus); for changes this Mac did not make itself (own writes update `seen` as they happen) it reindexes the affected workspace and emits `storage://pages-changed { workspaceId, pageIds }`. Frontend: the page list is invalidated; an open page with no pending edit reloads; one with a pending edit goes to Task 3. A file that does not parse is left out of this round (Review Focus 3).

- [ ] Tests: `diff_reports_added_modified_removed`, `own_writes_are_not_reported`, `a_file_still_being_written_is_skipped_this_round`, `placeholders_and_temp_files_are_ignored`, `an_unparseable_page_keeps_its_index_row`. Implement. Commit `feat: pick up changes made on another Mac`.

### Task 3: Conflicts

**Files:** Create `src-tauri/src/domain/storage/conflicts.rs`, conflict UI in `CloudSection.tsx`; modify `scan.rs`, `PageEditor.tsx`, `SyncStatusRow.tsx`.

A conflict is `{ id, pageId, workspaceId, title, foundAt, source: "edit" | "icloud", file }` with the losing version stored in `<app data>/sync/conflicts/<id>.json`. Sources: (a) an outside change to a page that has a pending edit here — this Mac's edit is saved to the page file, the outside version becomes the conflict (Review Focus 2); (b) files named `<uuid> <n>.json` in a `pages/` folder — iCloud's copies: the file is moved out of `pages/` into the conflict store (Review Focus 4). Commands: `list_conflicts`, `resolve_conflict { id, keep: "this" | "other" }` ("other" writes the stored version over the page, after backing the current one up — Task 4), both removing the conflict entry only after the write succeeded. The status row is red while any exist.

- [ ] Tests: `an_outside_change_under_a_pending_edit_becomes_a_conflict_and_the_edit_wins`, `icloud_conflict_copies_are_collected_and_not_indexed`, `resolving_with_the_other_version_replaces_the_page_and_keeps_a_backup`, `resolving_with_this_version_only_drops_the_copy`, `a_failed_resolve_keeps_the_conflict`. Implement. Commit `feat: keep both versions when a page conflicts`.

### Task 4: Backups before an overwrite

**Files:** Create `src-tauri/src/domain/storage/backups.rs`; modify `scan.rs`, `CloudSection.tsx`.

A shadow copy of every page file this Mac has seen lives in `<app data>/sync/shadow/<workspace>/<page>.json`, refreshed on every own write and every accepted outside change. When an outside change modifies or removes a page, the shadow's previous content is moved to `<app data>/sync/backups/<page>/<unix millis>.json` first. Limits: newest 10 per page, none older than 30 days (pruned after each scan). Commands: `list_backups { pageId? }`, `restore_backup { pageId, at }` (writes it back as the page, backing up the current one).

- [ ] Tests: `an_outside_overwrite_leaves_the_previous_version_as_a_backup`, `an_outside_delete_leaves_a_backup_and_restoring_brings_the_page_back`, `pruning_keeps_ten_and_drops_old_ones`. Implement; Settings → iCloud lists backups of recently changed pages with Restore. Commit `feat: back up a page before an outside change replaces it`.

### Task 5: Writes while iCloud is away

**Files:** Create `src-tauri/src/domain/storage/outbox.rs`; modify `pages::store` call sites through one `storage::write_page` / `storage::read_page` pair, `scan.rs`.

When a page write fails because the notes folder (or its `pages/`) cannot be reached, the page is written to `<app data>/sync/outbox/<workspace>/<page>.json` and the command succeeds; reads prefer a parked version. Each scan, if the folder is reachable again: for every parked page, if the file in the folder is still what `seen` recorded, write the parked version there; if it changed meanwhile, save the parked version as the page and the incoming one as a conflict (Review Focus 5). The status row is red while anything is parked.

- [ ] Tests: `a_write_to_a_missing_folder_is_parked_and_read_back`, `parked_writes_are_replayed_when_the_folder_returns`, `a_parked_write_against_a_changed_file_becomes_a_conflict`, `other_io_errors_are_not_swallowed`. Implement. Commit `feat: park saves while the iCloud folder is unreachable`.

### Task 6: Docs, manual procedure, review

- [ ] Update `docs/agents/{architecture,configuration,overview}.md`, `docs/development.md` (the `sync/` folder, `Damda Dev`), and add `docs/ui-scenarios/15-icloud.md` plus a manual two-Mac procedure (`docs/sync-manual-test.md`, Korean) covering what one Mac cannot verify.
- [ ] Whole-plan code review (fresh reviewer, this Review Focus) and `better-interface` on the iCloud tab and status row. Fix Critical / Important / `HIGH`; report the rest. Commit `docs: describe iCloud storage`. Do not push.
