# 02-window-behavior: Resize, minimize, move

- Priority: P0
- Preconditions: app running, main window visible.

## Steps
1. `resize-window` the main window small (e.g. 400×300; it stops at the 800×500 minimum), then large (e.g. 1200×800). Screenshot each.
2. `minimize`, then `restore`. Snapshot.
3. `move-window` to another position (another display if `list-displays` shows one). Screenshot.
4. Open Settings (`cmd+,` / `ctrl+,`) and repeat steps 2–3 on the settings window (`--window-id`). It is fixed-size (`"resizable": false`), so skip resizing.

## Expected
- At 800×500 the rail, sidebar, tabs and editor don't overlap; the outline panel and its toggle are hidden below 1000px wide.
- Settings tabs and rows don't overlap or overflow; the panel scrolls instead of cutting content.
- After restore, the snapshot has the same structure, names, and states as before minimize (refs differ).

## UX checks
- Is the minimum usable size sensible, or does the layout break before the OS stops resizing?
