# 09-editor: Editor, markdown paste, autosave

- Priority: P1
- Preconditions: app running with one page open. `pbcopy` is used for the paste step: save and restore the clipboard around it.

## Steps
1. Type a title into `pages.title` "Page title" / "페이지 제목". Press `return`.
2. Type a sentence, wait two seconds, and read the page file.
3. Type a word and quit within half a second (`press --force cmd+q`). Launch again.
4. Put a markdown note on the clipboard (h1–h3, a three-level list, a fenced `yaml` block of ~300 lines, a fenced `bash` block) and paste into an empty paragraph (a real `cmd+v`; `osascript` keystroke works).
5. Put `# not a heading` on the clipboard and paste inside a code block.
6. Type `/` and pick "Two Columns"; type in the left column.
7. Hover a code block and click `editor.copy` "Copy" / "복사".
8. Click entries in `outline.title` "Outline" / "목차"; scroll the page; toggle the panel with `outline.toggle`.
9. Click `pages.icon` "Page icon" / "페이지 아이콘", enter an emoji, press `return`. Clear it the same way.

10. On a page where a word occurs three times (once inside a code block), press `cmd+f`, type the word into `editor.find` "Find in page" / "페이지에서 찾기", press `return` twice, `shift+return` once, then `escape`. Read the page file before and after.

## Expected
- Step 1: the tab and the tree row show the title about a second later; `return` moves the cursor into the first block.
- Step 2: the file is pretty-printed JSON whose `content` holds the sentence; no `*.tmp` beside it.
- Step 3: the word is in the file and on screen after relaunch.
- Step 4: headings, nested list items and two `codeBlock`s (`yaml`, `shellscript`) appear; the code is highlighted; typing in the long block stays responsive. No `[Unhandled error]` in the dev log.
- Step 5: the text is inserted as is, in the same code block.
- Step 6: a `columnList` with two `column`s is saved.
- Step 7: the button reads `editor.copied` and the clipboard holds the block's text.
- Step 8: the page scrolls to the heading and the cursor moves there; the entry nearest the top has `aria-current`; the panel's state survives a relaunch.
- Step 9: the emoji shows in the title area, the tab and the tree; clearing returns the default page glyph.
- Step 10: the bar opens at the bottom with focus in the input; the count reads `1 / 3`, then `2 / 3`, `3 / 3`, `2 / 3`; every match is highlighted and the current one is scrolled into view; `escape` removes the bar and the highlights and leaves the selection on the match. The page file is unchanged. `cmd+f` does nothing on a database page.

## UX checks
- Light and dark: are the editor's menus, selection and code blocks readable in both?
- Is anything in the editor still in the wrong language after switching the app language and reopening the tab?
