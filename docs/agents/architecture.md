---
title: Architecture
scope: "**"
applies_to: deciding where code belongs, tracing a request, touching app lifecycle
related:
  - ./structure.md
  - ./conventions/rust-modules.md
  - ./conventions/tauri-commands.md
  - ./libs/react-query.md
---

# Architecture

> One process, two halves: a React SPA (one bundle, one screen per window label) and Rust. The frontend reaches Rust only through `call()` → `#[tauri::command]`. Front and back are split into **domains with the same name** on both sides.

## Request path

```
component
  → queries/<domain>.tsx        React Query hook (cache, loading, invalidation)
  → apis/<domain>.ts            typed function per command
  → shared/api  call<T>()       the only `invoke` caller; rejects with AppError
  ⇢ IPC
  → domain/<name>/commands.rs   #[tauri::command], thin: lock state, call domain API
  → domain/<name>/mod.rs        public domain API: validation + rules
  → domain/<name>/repository.rs SQL for this domain's tables
  → domain/pages/store.rs       page files (`<notes_dir>/workspaces/<ws>/pages/<id>.json`), the source of truth for notes
  → shared/db.rs                Connection (opened + migrated at startup)
```

Errors travel back as `AppError` → `{ code, message }` ([error-handling](./conventions/error-handling.md)).

## Rust layers

| Layer | Path | May import `tauri`? |
| ----- | ---- | ------------------- |
| Assembly | `lib.rs` | yes — plugins, setup, `generate_handler!` only |
| App shell | `app/` (state, window, menu, tray, updater, autostart, i18n, quit) | yes |
| Domain adapters | `domain/<name>/commands.rs` | yes |
| Domain core | `domain/<name>/{mod,model,repository,store}.rs` | **no** |
| Infrastructure | `shared/` (db, error, migrations) | **no** |

Dependencies point one way: `commands → domain core → shared`. The app shell may call a domain's public API (e.g. `updater` reads `settings::auto_update`).

## State

- `AppState { db: Mutex<Connection>, notes_dir: PathBuf }` (`app/state.rs`) — one connection, locked per command, and the root of the page files.
- **Notes live in files, not in SQLite.** Layout of `notes_dir` (format 2, `format.json`):

  ```text
  workspaces/<ws_id>/workspace.json        name, position
  workspaces/<ws_id>/pages/<id>.json       one page: meta, tag ids, cover, BlockNote content
  workspaces/<ws_id>/attachments/<page_id>/<uuid>.<ext>
  workspaces/<ws_id>/tags.json             the workspace's tag list
  ```

  `app.db` holds only indexes of these (`workspaces`, `pages`, `tags`, `page_tags`, the FTS5 table `page_text`); `workspaces::reindex_all` rebuilds all of them at startup. Every mutation writes the file first, then the index. Never put SQLite files in `notes_dir`.
- **A page is addressed by id.** Commands look up its workspace in the index (`pages::locate`); only `list_*`, `create_page`, `create_tag` and `search_pages` take a `workspaceId`. Pages, tags, trash and search never cross workspaces.
- **Nothing is deleted from disk except by `pages::purge`** (trash → "Delete forever", confirmed in the UI) and `workspaces::delete` (empty workspaces only). `workspaces::store::init` migrates the format-1 folder by moving files.
- **Attachments** are referenced from content as `attachment://<page_id>/<file>` (`src/utils/attachmentRef.ts`), never by path. The webview loads them through the asset protocol (scope `$APPDATA/notes/**/attachments/**`, plus the iCloud folder allowed at runtime); files and links are opened by Rust commands (`open_attachment`, `open_external`) that validate what they are given.
- **Where the notes folder is** (`domain/storage`): `settings.storage` is `local` (`<app data>/notes`) or `icloud` (`~/Library/Mobile Documents/com~apple~CloudDocs/Damda`, `Damda Dev` in debug builds). `AppState::notes()` returns it; it changes only in `move_to_icloud`, which copies, switches, and renames the local folder to `notes.before-icloud-<time>` (never deletes), and in `move_to_local` (the Settings switch turned off), which copies the iCloud folder back to `<app data>/notes`, switches, stops the tracker, and leaves the iCloud folder alone. macOS does the syncing; the app only reads and writes files.
- **Another Mac writes the same folder** (`storage/tracker.rs`, active in iCloud mode only). `app/sync.rs` scans every 5 s under the DB lock; a change this Mac did not make reindexes and emits `storage://pages-changed`. The stores report their own writes (`tracker::own_write` / `own_remove`). Under `<app data>/sync/`, per Mac: `shadow/` (last known copy of each page), `backups/` (a page before an outside change replaced or removed it; ten per page, thirty days), `conflicts/` (the version that lost; shown in Settings → iCloud until the user chooses), `outbox/` (page saves made while the folder was away; written back by the next scan). A content save over an outside version the editor never showed keeps that version as a conflict (`guard_overwrite`; the editor acks with `ack_page_change` when it loads). Nothing in these folders is removed except by the user or the backup limits.
- **Notion import** (`domain/notion`): `convert.rs` is pure (Notion block, rich text, schema, row and view JSON → Damda JSON, with notes about what was approximated); `mod.rs` walks the chosen pages and databases through the `Api` trait and writes each page whole with `pages::import`. The real client is `app/notion_http.rs` (API version `2026-03-11`, three requests a second, retry on 429). A page keeps the Notion page's id, so links need no mapping and a second import updates in place; `extra.notion.importedAt` tells whether the page was edited here since (then it is skipped unless the user asked to overwrite). Notion-hosted files are downloaded into attachments during the import. The token comes with each command and is never stored or logged. The import runs on its own thread and reports through `import://progress` and `import://done`.
- **Databases** are pages. A page of kind `database` carries `database` (property definitions and views) in its file; each of its child pages is a row and carries `properties` (property id → value). Rust validates only the outline and size of both and indexes a row's values in `pages.properties` (JSON); what a property type, filter or sort means lives in `src/utils/database.ts` (pure, unit-tested). Views read rows from the page list the frontend already has. Rows are left out of the sidebar tree (`buildTree`). A value or definition this version does not understand is kept and shown as plain text.
- **Tags are database columns**, as in Notion: a multi-select property whose options belong to that database. Pages have no tags of their own. `tags::into_properties` moved the old workspace-wide page tags into their databases once, at startup (the old ids stay in `extra.legacyTags` and `tags.json` is kept; nothing is deleted). The `tags` domain and table remain only for that and for reading old files.
- **Search** (`domain/search`): `page_text` is a trigram FTS5 table fed by every page write (a row's select and multi-select values are indexed as their option names, and re-indexed when its database's options change); queries under three characters fall back to `LIKE`. The query is always one quoted phrase, never FTS syntax.
- `UpdateState` (`app/updater.rs`) — update status and the downloaded bundle, in memory.
- Each **window is a separate JS context**: React Query caches and Zustand stores are per window. Cross-window changes are broadcast as Tauri events ([react-query](./libs/react-query.md#multiple-windows)).

## Startup (`lib.rs` → `setup`)

1. Plugins: single-instance (must be first; a second launch calls `show_main`), log, autostart, updater.
2. Open + migrate `app.db` in the app data dir. `notes_dir` = `<app data dir>/notes`: `workspaces::store::init` (creates or migrates the layout, ensures one workspace), then `workspaces::reindex_all` so the indexes match the files → `manage(AppState)`.
3. macOS app menu (needs `AppState` for its localized labels — keep it after `manage`).
4. Build windows. They are `create: false` in `tauri.conf.json` so no webview can call a command before state exists.
5. Tray, then the periodic updater thread.

## Windows

| Label | Screen | Opened by |
| ----- | ------ | --------- |
| `main` | `src/app/App.tsx` (icon rail, page tree, tabs, block editor, outline) | launch, tray "Open", Dock click (`RunEvent::Reopen`), second launch |
| `settings` | `src/app/settings/SettingsApp.tsx` | `Cmd+,` app menu (macOS), `Ctrl+,` keydown (`useSettingsShortcut`), tray "Settings" |

Both windows use `titleBarStyle: Overlay` + `hiddenTitle`: there is no title bar, the traffic lights sit over the page, and the page marks its own drag areas with `data-tauri-drag-region` (rail, the strip above the page tree, the tab bar's empty space; the title row in Settings). This needs `core:window:allow-start-dragging` in `capabilities/default.json`. When the sidebar is collapsed the tab bar starts right of the traffic lights.

The tray's "New Page" shows the main window and emits `pages://new`; `TabBar` creates the page in the workspace on screen.

The rail shows an update button when `update://status` is `ready`; it opens Settings on the Updates tab (`open_settings { tab }` → `settings://opened` payload).

Closing any window **hides** it (`window::hide_on_close`); the app lives in the tray until "Quit". `show_settings` emits `settings://opened` so the page resets to its first tab.

**Quitting** (`app/quit.rs`): the first `RunEvent::ExitRequested` (Cmd+Q, tray Quit, restart) is held for 400 ms while `app://before-quit` is emitted; `useAutosave` flushes pending edits on it, then the app exits. Without this, an edit typed less than a second before quitting is lost.

## Updater

- Release builds only: checks GitHub Releases `latest.json` at startup and every 6 h while `settings.auto_update` is on.
- Downloads in the background; installs only when the user picks "Restart to Update" (tray or Settings → Updates).
- A ready update is still re-checked (periodically and right before install); a newer release replaces the download, so one restart always lands on the latest version.
- Status changes emit `update://status` and rebuild the tray menu.
