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
  → domain/pages/store.rs       page files (`<notes_dir>/pages/<id>.json`), the source of truth for notes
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
- **Notes live in files, not in SQLite.** `<notes_dir>/pages/<id>.json` holds one page each; the `pages` table in `app.db` is an index that `pages::reindex` rebuilds from the files. Every mutation writes the file first, then the index. Never put SQLite files in `notes_dir`.
- `UpdateState` (`app/updater.rs`) — update status and the downloaded bundle, in memory.
- Each **window is a separate JS context**: React Query caches and Zustand stores are per window. Cross-window changes are broadcast as Tauri events ([react-query](./libs/react-query.md#multiple-windows)).

## Startup (`lib.rs` → `setup`)

1. Plugins: single-instance (must be first; a second launch calls `show_main`), log, autostart, updater.
2. Open + migrate `app.db` in the app data dir. `notes_dir` = `<app data dir>/notes`: `pages::store::init`, then `pages::reindex` so the index matches the files → `manage(AppState)`.
3. macOS app menu (needs `AppState` for its localized labels — keep it after `manage`).
4. Build windows. They are `create: false` in `tauri.conf.json` so no webview can call a command before state exists.
5. Tray, then the periodic updater thread.

## Windows

| Label | Screen | Opened by |
| ----- | ------ | --------- |
| `main` | `src/app/App.tsx` (icon rail, page tree, tabs, block editor, outline) | launch, tray "Open", Dock click (`RunEvent::Reopen`), second launch |
| `settings` | `src/app/settings/SettingsApp.tsx` | `Cmd+,` app menu (macOS), `Ctrl+,` keydown (`useSettingsShortcut`), tray "Settings" |

Both windows use `titleBarStyle: Overlay` + `hiddenTitle`: there is no title bar, the traffic lights sit over the page, and the page marks its own drag areas with `data-tauri-drag-region` (rail, the strip above the page tree, the tab bar's empty space; the title row in Settings). This needs `core:window:allow-start-dragging` in `capabilities/default.json`. When the sidebar is collapsed the tab bar starts right of the traffic lights.

The rail shows an update button when `update://status` is `ready`; it opens Settings on the Updates tab (`open_settings { tab }` → `settings://opened` payload).

Closing any window **hides** it (`window::hide_on_close`); the app lives in the tray until "Quit". `show_settings` emits `settings://opened` so the page resets to its first tab.

**Quitting** (`app/quit.rs`): the first `RunEvent::ExitRequested` (Cmd+Q, tray Quit, restart) is held for 400 ms while `app://before-quit` is emitted; `useAutosave` flushes pending edits on it, then the app exits. Without this, an edit typed less than a second before quitting is lost.

## Updater

- Release builds only: checks GitHub Releases `latest.json` at startup and every 6 h while `settings.auto_update` is on.
- Downloads in the background; installs only when the user picks "Restart to Update" (tray or Settings → Updates).
- A ready update is still re-checked (periodically and right before install); a newer release replaces the download, so one restart always lands on the latest version.
- Status changes emit `update://status` and rebuild the tray menu.
