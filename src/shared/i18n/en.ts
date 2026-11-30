/** Base dictionary. Every other locale is typed `Dict`, so a missing key fails `yarn typecheck`. */
export const en = {
  settings: {
    title: 'Settings',
    tabs: { general: 'General', updates: 'Updates' },
    theme: 'Theme',
    language: 'Language',
    launchAtLogin: 'Launch at login',
    system: 'System',
    light: 'Light',
    dark: 'Dark',
  },
  updates: {
    title: 'Updates',
    version: (v: string) => `Version ${v}`,
    check: 'Check for Updates',
    restart: 'Restart to Update',
    auto: 'Automatically check for updates',
    idle: 'Not checked yet',
    checking: 'Checking…',
    upToDate: 'Up to date',
    ready: (v: string) => `Version ${v} is ready`,
    failed: 'Update check failed',
  },
  nav: {
    pages: 'Pages',
    settings: 'Settings',
    label: 'Navigation',
  },
  workspaces: {
    switcher: (name: string) => `Workspace: ${name}`,
    menu: 'Workspaces',
    new: 'New workspace…',
    rename: 'Rename…',
    delete: 'Delete this workspace',
    deleteHint: 'Only an empty workspace can be deleted, and one must remain.',
    namePlaceholder: 'Workspace name',
  },
  pages: {
    untitled: 'Untitled',
    title: 'Page title',
    icon: 'Page icon',
    newPage: 'New page',
    newSubpage: 'Add a subpage',
    empty: 'No pages yet.',
    nothingOpen: 'No page is open. Pick one in the sidebar, or create a new page.',
    closeTab: 'Close tab',
    rowMenu: 'Page actions',
    moveUp: 'Move up',
    moveDown: 'Move down',
    indent: 'Indent',
    outdent: 'Outdent',
  },
  editor: {
    copy: 'Copy',
    copied: 'Copied',
  },
  outline: {
    title: 'Outline',
    empty: 'Headings on this page appear here.',
    toggle: 'Show or hide the outline',
  },
  sync: {
    localOnly: 'Saved on this Mac only',
  },
  /** Keyed by `AppError.code` (src-tauri/src/shared/error.rs). */
  errors: {
    INVALID_INPUT: "That value isn't allowed.",
    NOT_FOUND: 'That page no longer exists.',
    DB: "Couldn't save to the database.",
    IO: "Couldn't read or write a file.",
    SCHEMA_TOO_NEW: 'This data was created by a newer version of the app. Please update the app.',
    UNKNOWN: 'Something went wrong.',
    dismiss: 'Dismiss',
  },
};

export type Dict = typeof en;
