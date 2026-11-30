# 11-trash: Trash

- Priority: P1
- Preconditions: a `ZZ-test` workspace with a page that has a subpage.

## Steps
1. Row menu of the parent → `pages.moveToTrash`.
2. Rail → `nav.trash`.
3. `trash.restore` on the entry; go back to `nav.pages`.
4. Trash it again, open the trash, press `trash.deleteForever`.
5. Press `escape`; press `trash.deleteForever` again and confirm.

## Expected
- Step 1: the page and its subpage leave the tree; their tabs close; the files stay on disk.
- Step 2: one entry (the parent only).
- Step 3: parent and subpage are back where they were.
- Step 4: a modal dialog names the page; focus is on `common.cancel`.
- Step 5: Escape changes nothing. After confirming, the page files and `attachments/<page_id>/` are gone and the trash shows `trash.empty`.
