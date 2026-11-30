# 12-attachments: Images, files, covers, links

- Priority: P1
- Preconditions: a `ZZ-test` page open. Save and restore the clipboard around paste steps. Do not send global keystrokes while another app is in front.

## Steps
1. Paste an image into the page; relaunch.
2. `/file`, upload a PDF, double-click the block.
3. Hover the title area → `pages.addCover`, pick an image; then `pages.removeCover`.
4. Click `pages.icon` → `pages.uploadIcon`, pick an image.
5. Row menu → `pages.copyLink`; paste it over selected text in another page; click the link (and `cmd`-click).
6. Type a web address, click it. Make a link to `file:///etc/hosts` and click it.
7. Delete the image file under `attachments/` by hand and reopen the page.

## Expected
- Step 1: `attachments/<page_id>/<uuid>.png` exists; the content holds `attachment://…`; the image shows after relaunch.
- Step 2: the PDF opens in the default app.
- Step 3: a 180px cover above the title; removing clears `cover` in the page file.
- Step 4: the image shows as the icon in the title, tab and tree.
- Step 5: the page opens in the current tab (a new tab with `cmd`); a link to a page that is gone shows `errors.NOT_FOUND`.
- Step 6: the web address opens in the browser; the `file:` link does nothing.
- Step 7: the page opens and the block shows BlockNote's broken-image state.
