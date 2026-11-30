/** Workspace layout of this window. Restored from `localStorage` on start; never synced. */
export interface PagesState {
  /** Open page ids, left to right. */
  tabs: string[];
  activeTabId?: string;
  expandedIds: string[];
  sidebarCollapsed: boolean;
  outlineCollapsed: boolean;
  openPage: (id: string, newTab?: boolean) => void;
  closeTab: (id: string) => void;
  pruneTabs: (existing: string[]) => void;
  toggleExpanded: (id: string) => void;
  /** Expands the given pages; already expanded ones stay as they are. */
  expand: (ids: string[]) => void;
  toggleSidebar: () => void;
  toggleOutline: () => void;
}
