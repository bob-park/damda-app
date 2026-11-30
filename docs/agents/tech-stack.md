---
title: Tech Stack
scope: "**"
applies_to: checking a library or tool version, adding a dependency
related:
  - ./overview.md
  - ./build-run.md
---

# Tech Stack

> Versions are pinned in `../../mise.toml` (Node/Yarn), `package.json` (frontend), and `src-tauri/Cargo.toml` (Rust). Ask the user before adding, removing, or bumping a dependency.

| Area | Choice | Pinned in |
| ---- | ------ | --------- |
| Toolchain | Node 26, Yarn 4.18.1 (`nodeLinker: node-modules`) via mise | `../../mise.toml`, `package.json#packageManager` |
| Rust | stable, edition 2024 | `src-tauri/Cargo.toml` |
| Desktop shell | Tauri 2 (`tray-icon`, `image-png`) | `src-tauri/Cargo.toml` |
| Tauri plugins | single-instance, log, updater, autostart | `src-tauri/Cargo.toml` |
| DB | SQLite via `rusqlite` (`bundled`) | `src-tauri/Cargo.toml` |
| Errors | `thiserror` | `src-tauri/Cargo.toml` |
| Page ids | `uuid` 1 (`v4`) | `src-tauri/Cargo.toml` |
| Open files / links | `tauri-plugin-opener` 2, called from Rust only (`open_attachment`, `open_external`) | `src-tauri/Cargo.toml` |
| Link previews | `reqwest` 0.13 (`rustls`), public http(s) hosts only | `src-tauri/Cargo.toml` |
| Attachments in the webview | Tauri `protocol-asset` feature + `app.security.assetProtocol` scope | `src-tauri/Cargo.toml`, `tauri.conf.json` |
| Search | SQLite FTS5, `trigram` tokenizer (bundled SQLite) | — |
| OS locale | `sys-locale` (native tray/menu labels) | `src-tauri/Cargo.toml` |
| UI | React 19, TypeScript 6, Vite 8 | `package.json` |
| Styling | Tailwind CSS 4 (`@tailwindcss/vite`) + daisyUI 5, `classnames` | `package.json` |
| Editor | BlockNote 0.57 (`@blocknote/core`, `react`, `mantine`, `code-block`, `xl-multi-column`) on Mantine 9 (`@mantine/core`, `@mantine/hooks`). `xl-multi-column` is GPL-3.0, which is why the app is | `package.json` |
| Server state | `@tanstack/react-query` 5 (+ devtools in dev) | `package.json` |
| Client state | `zustand` 5 + `immer` | `package.json` |
| Lint/format | ESLint 9 + `@bob-park/eslint-config-bobpark` 1, Prettier 3 + `@bob-park/prettier-config-bobpark` 1 (GitHub Packages) | `package.json`, `eslint.config.mjs`, `.yarnrc.yml` |
| Dev env | `dotenv-cli` (loads `.env.development.local` for the dev run) | `package.json` |
| Tests | `cargo test`, Node built-in `node:test` | — |

Notes:

- BlockNote: all five packages stay on the same version. Check its docs (`npx ctx7@latest docs /typecellos/blocknote "<topic>"`) before using an API from memory; 0.57 enables highlighting with the `syntaxHighlighter` extension, and pasted fence languages go through `normalizeFenceLanguages` because the library throws on aliases such as `bash`.
- TypeScript stays on 6.x: `typescript-eslint` 8 (pulled in by the bobpark ESLint config) accepts `typescript` `<6.1.0` in its peer range. Check that range before bumping TypeScript.
- `eslint.config.mjs` overrides one rule: `no-void` allows `void` as a statement, because `no-floating-promises` asks for it on fire-and-forget promises.
- `.yarnrc.yml` sets `npmMinimalAgeGate: 0` (no age gate, globally and for the `@bob-park` scope) and `enableScripts: true` (dependency install scripts run).
