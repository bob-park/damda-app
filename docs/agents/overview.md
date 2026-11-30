---
title: Project Overview
scope: "**"
applies_to: onboarding, deciding whether a change fits the template
related:
  - ./tech-stack.md
  - ./architecture.md
  - ./structure.md
---

# Project Overview

> Damda is a Mac-only, single-user, Notion-style notes app (Tauri 2, Rust + React). Pages form a tree, open in tabs, and are edited in a block editor that saves each page as a JSON file. The design is in [`docs/superpowers/specs/`](../superpowers/specs/) and is built in six plans ([`docs/superpowers/plans/`](../superpowers/plans/)).

## What it is

- Built on the `template-rust-app` skeleton: settings window, tray, SQLite, auto-update, i18n, release and versioning scripts are the template's and still work the same way.
- What Plan 1 added:
  - `pages` domain (Rust + frontend): page files under `<app data dir>/notes/pages/`, a rebuildable index in `app.db`, commands and React Query hooks
  - main window: icon rail, page tree (drag to move), tabs, BlockNote editor with autosave, outline panel
- What Plan 2 added: workspaces (separate note spaces, switched at the top of the sidebar), trash, image and file attachments, covers and image icons, page links, callout / contents / subpage / bookmark blocks, tags, search (⌘K).
- What Plan 3 added: databases — a page whose subpages are rows with typed properties (text, date, select, multi-select, checkbox, URL, tags), shown as a table, list or board with filter, sort and grouping, as a full page or inline in another page.
- What Plan 4 added: iCloud Drive — Settings → iCloud moves the notes into `iCloud Drive/Damda`; changes from another Mac are picked up, conflicting versions and pre-overwrite backups are kept, and saves made while the folder is away are written back later. The sidebar status row is gray (this Mac), green (iCloud) or red (needs attention).
- What Plan 5 added: Notion import — Settings → Import takes an integration secret, lists the pages and databases it can reach, and brings the chosen ones over with their subpages, rows, views, images and files; the result lists what was left as it is and what was moved differently.
- Not built yet (later plans): new icons.

## What it is not

- No accounts, no server, no collaboration. The "backend" is the Rust side of the same app.
- Not a component library. UI pieces exist only where a screen needs them.
- No CI build. Releases are built, signed and uploaded from a personal Mac ([release](./workflow/release.md)).

## Platforms

- macOS 14 or later, Apple Silicon only, Developer ID signed and notarized (App Store Connect API key).
- No Windows or Linux build. The Windows release scripts (`scripts/*.ps1`) are template leftovers and unused.

## Names

`Damda` (productName) · `com.bobpark.damda` (identifier) · `damda-app` / `damda_app_lib` (crate) · `bob-park/damda-app` (repo). License: GPL-3.0-only.
