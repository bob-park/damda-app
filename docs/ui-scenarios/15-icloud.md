# 15-icloud: iCloud storage

- Priority: P1
- Preconditions: a debug build (it uses `iCloud Drive/Damda Dev`, never the real `Damda` folder). Only send input while Damda is the frontmost app. Do not press `cloud.move` on a profile whose notes matter.

## Steps
1. Main window, local mode: the status row at the bottom of the sidebar is gray with `sync.localOnly`. Press it.
2. Settings opens on the `settings.tabs.icloud` tab: a row `cloud.label` with the hint `cloud.local` and a switch that is off (disabled when iCloud Drive does not exist). No folder path is shown.
3. Turn the switch on, read the dialog (`cloud.confirmTitle`), cancel. Nothing changed; the switch is still off.
4. Turn it on again and confirm. The switch is on and the hint is `cloud.icloud`; the status row turns green (`sync.icloud`); every page is still there.
5. In Finder, edit the title inside a page file of `iCloud Drive/Damda Dev` (stand-in for another Mac). Within about ten seconds the page shows the new title, and Settings → iCloud lists the old version under `cloud.backups`. Press `cloud.restore`: the old title is back.
6. Copy a page file to `<id> 2.json` beside it. It disappears from the folder and appears under `cloud.conflicts`; the status row is red (`sync.problem`). `cloud.keepMine` removes it from the list.
7. Turn the switch off, read the dialog (`cloud.offConfirmTitle`), confirm. The switch is off, the hint is `cloud.local`, the status row is gray, every page is still there, and `iCloud Drive/Damda Dev` still has its files.

## Expected
- The local folder is kept as `notes.before-icloud-<time>` in the app data folder.
- No page is lost or duplicated in the tree by steps 5–6.
- Light/dark and ko/en: the iCloud tab and the status row read correctly.
