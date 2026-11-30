# 13-tags-search: Tags, search, custom blocks

- Priority: P1
- Preconditions: a `ZZ-test` workspace with two pages, one containing Korean text and a long code block.

## Steps
1. On a page press `tags.add`, type `zz-rust`, press `return`. Add a second tag.
2. In the picker press a tag's edit button: rename it, pick a color, then delete it and confirm.
3. Press `cmd+k`; type part of a Korean word from the body; use the arrow keys and `return`.
4. Search for `"`, `*`, `NEAR(`, one Hangul syllable, an emoji.
5. Click a tag chip on a page.
6. In the editor insert, from the slash menu, `editor.callout`, `editor.toc`, `editor.subPage`, `editor.bookmark` (paste a real web address, then a nonsense host).
7. Tray → "New Page" with the main window hidden.

## Expected
- Step 1: chips appear under the title; `tags.json` and the page file hold them.
- Step 2: the chip follows the rename and color; after delete it is gone from every page that had it.
- Step 3: the page is found by a substring; `return` opens it and closes the dialog.
- Step 4: results or `search.empty`, never an error banner.
- Step 5: the search dialog opens narrowed to that tag and lists the pages that carry it.
- Step 6: each block renders and survives a relaunch; the subpage appears in the tree; a real address becomes a card with title and host; the nonsense host becomes a plain-URL card within about five seconds while typing elsewhere stays responsive.
- Step 7: the main window shows with a new page open in a tab.
