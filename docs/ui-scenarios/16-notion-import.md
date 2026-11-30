# 16-notion-import: Import from Notion

- Priority: P1
- Preconditions: a Notion internal integration secret with access to a small test page (one subpage, one image, one inline database with a few rows) and a `ZZ-test` workspace in Damda. Only send input while Damda is the frontmost app. Never paste the secret into a report or a log.

## Steps
1. Settings → `settings.tabs.import`. With a wrong secret, `importer.find` shows `importer.badToken`.
2. With the real secret, `importer.find` lists the test page under `importer.choose`.
3. Choose `ZZ-test` under `importer.into`, press `importer.start`. The count rises and `importer.cancel` is offered.
4. When `importer.done` shows: the page, its subpage and the database are in the `ZZ-test` tree; the image shows; the database has its rows, properties and views.
5. Rename one imported page in Damda, import again: that page is listed under `importer.skipped`, the others are refreshed, nothing is duplicated.
6. Turn on `importer.overwrite`, import again: the renamed page has its Notion title back.

## Expected
- No duplicate pages after steps 5–6.
- Anything listed under `importer.notes` still has its text in the page.
- Light/dark and ko/en: the tab reads correctly.
