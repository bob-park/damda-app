# 08-pages: Page tree and tabs

- Priority: P1
- Preconditions: app running, main window visible. Start with an empty notes folder if possible (see `docs/development.md`).

## Steps
1. Click `pages.newPage` "New page" / "새 페이지" in the sidebar twice.
2. Focus the first tree row and click `pages.newSubpage` "Add a subpage" / "하위 페이지 추가".
3. Click a tree row; then click another with `cmd` held.
4. On the last top-level row open `pages.rowMenu` "Page actions" / "페이지 메뉴" and choose `pages.moveUp`, then `pages.indent`.
5. Drag (`drag --headed`) a row onto the middle of another row, then onto its top edge.
6. Drag a parent row onto its own child.
7. Close a tab with its `pages.closeTab` button, another with `cmd+w`. Press `cmd+n`.
8. Quit from the tray and launch again.

## Expected
- Step 1: two `treeitem`s named `pages.untitled`; each new page opens in the current tab.
- Step 2: the parent row gets `expanded`; the child is indented and opens.
- Step 3: a plain click replaces the active tab; `cmd`-click adds a tab. Opening an already open page selects its tab.
- Step 4: the order changes; then the page becomes a child of the row above it. Impossible moves are disabled menu items.
- Step 5: the row becomes a child; then it sits before the target.
- Step 6: nothing moves and a `role="alert"` shows `errors.INVALID_INPUT`.
- Step 7: tabs close (the right neighbour becomes active); `cmd+n` creates a page in a new tab. With no tab open the main area shows `pages.nothingOpen`.
- Step 8: the same tabs, active tab and expanded rows come back.
- Files: one `pages/<id>.json` per page under the notes folder, no `*.tmp`.

## UX checks
- Is it clear where a dragged page will land before the drop?
- Can every action be done without a mouse (arrow keys, Enter, the row menu)?
