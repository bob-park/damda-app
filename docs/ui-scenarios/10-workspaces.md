# 10-workspaces: Workspaces

- Priority: P1
- Preconditions: app running. Use a workspace named `ZZ-test`; never touch the user's own.

## Steps
1. Click the switcher at the top of the sidebar (`workspaces.switcher`), choose `workspaces.new`, type `ZZ-test`, press `return`.
2. Create a page in it. Switch to the first workspace with `cmd+1`, back with `cmd+2`.
3. Open the switcher: look at `workspaces.delete`.
4. Choose `workspaces.rename`, change the name, press `return`.
5. Move the page to the trash and delete it forever (scenario 11), then delete the workspace.

## Expected
- Step 1: the sidebar shows the new workspace with an empty tree; the menu is closed.
- Step 2: each workspace shows its own tree and restores its own tabs.
- Step 3: Delete is disabled with `workspaces.deleteHint` while the workspace has pages (trash included) or is the only one.
- Step 4: the new name shows in the switcher and in `workspaces/<id>/workspace.json`.
- Step 5: the workspace folder is gone and another workspace is shown.
