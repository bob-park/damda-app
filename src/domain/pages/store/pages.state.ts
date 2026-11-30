/**
 * Layout of this window: which workspace is shown, and its tabs and expanded rows.
 * Restored from `localStorage` on start; never synced.
 */
export interface PagesState {
  /** The workspace on screen; unset until the workspace list has loaded. */
  workspaceId?: string;
  /** Stores the current tabs under the old workspace and shows the new one's. */
  setWorkspace: (id: string) => void;
  /** Drops the remembered tabs of a workspace that was deleted. */
  forgetWorkspace: (id: string) => void;
  /** Open page ids, left to right. */
  tabs: string[];
  activeTabId?: string;
  expandedIds: string[];
  /** The search dialog, when open, and the tags it is narrowed to. */
  search?: { tagNames: string[] };
  openSearch: (tagName?: string) => void;
  closeSearch: () => void;
  toggleSearchTag: (name: string) => void;
  sidebarCollapsed: boolean;
  /** What the sidebar shows. Not remembered across launches. */
  sidebarView: 'pages' | 'trash';
  showSidebar: (view: 'pages' | 'trash') => void;
  outlineCollapsed: boolean;
  openPage: (id: string, newTab?: boolean) => void;
  closeTab: (id: string) => void;
  pruneTabs: (existing: string[]) => void;
  toggleExpanded: (id: string) => void;
  /** Expands the given pages; already expanded ones stay as they are. */
  expand: (ids: string[]) => void;
  toggleSidebar: () => void;
  toggleOutline: () => void;
  /** Sidebar width in pixels; kept within `SIDEBAR_WIDTH`. */
  sidebarWidth: number;
  setSidebarWidth: (width: number) => void;
  /** Outline panel width in pixels; kept within `OUTLINE_WIDTH`. */
  outlineWidth: number;
  setOutlineWidth: (width: number) => void;
}
