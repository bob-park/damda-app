# 14-databases: Databases

- Priority: P1
- Preconditions: a `ZZ-test` workspace. Only send input while Damda is the frontmost app.

## Steps
1. Sidebar → `database.new`. Press `database.newRow` three times and give the rows titles.
2. `database.properties` → add one property of each type (`database.types.*`). Fill one cell of each type; create two options in the select.
3. Open a column header: rename it, change its type, hide it, then show it again from `database.properties`. Drag a column edge.
4. `database.filter` → check two options of the multi-select and one of the select; type part of a tag name into `database.tagSearch`; press `database.clearTags`. `database.sort` → sort by the date, descending.
5. `+` next to the view tabs → `database.views.board`; set `database.group` to the select. Drag a card to another column; change another card with its move control.
6. Add a `database.views.list` view; press the selected tab again and rename it; delete the board view.
7. Press `database.open` on a row; edit a property under its title; go back to the database.
8. In an ordinary page: slash menu → `database.new`; add a row in the inline database; press `database.openFull`.
9. Delete a property (confirm). Quit and relaunch.

## Expected
- Step 1: the database shows in the tree with the database glyph; its rows do not.
- Step 2: each cell keeps its value after leaving it; `workspaces/<ws>/pages/<row>.json` holds `properties`.
- Step 3: name, type and width persist; a value that no longer fits its type shows as empty and is still in the row file.
- Step 4: a row shows when it holds either checked multi-select option and the checked select option; checked tags move under `database.tagsSelected` and keep focus; each tag shows how many rows hold it; the search narrows the list without saving; clearing brings every row back. Rows are in date order with empty dates last; the toolbar buttons show the number of filters and sorts.
- Step 5: one column per option plus `database.none`; moving a card changes the property in the table view too.
- Step 6: views switch, rename and delete; the last view cannot be deleted.
- Step 7: the row page lists the properties between the title and the text; the table shows the change.
- Step 8: the inline database works inside the page; typing in its cells does not type into the page around it.
- Step 9: the property is gone from every view; after relaunch the same view of each database is shown.
