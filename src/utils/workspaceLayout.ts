/** Tabs and expanded tree rows of one workspace. */
export interface Layout {
  tabs: string[];
  activeTabId?: string;
  expandedIds: string[];
}

/** What `localStorage` holds: the layout of every workspace, and the window-wide switches. */
export interface Saved {
  workspaceId?: string;
  layouts: Record<string, Layout>;
  /** A layout stored before workspaces existed; adopted by the first workspace that has none. */
  legacy?: Layout;
  sidebarCollapsed: boolean;
  outlineCollapsed: boolean;
  /** Width of the sidebar in pixels, as the user dragged it. */
  sidebarWidth: number;
  /** Width of the outline panel in pixels, as the user dragged it. */
  outlineWidth: number;
}

/** How wide a panel may be dragged, in pixels. */
export interface WidthBounds {
  min: number;
  default: number;
  max: number;
}

export const SIDEBAR_WIDTH: WidthBounds = { min: 180, default: 210, max: 480 };
export const OUTLINE_WIDTH: WidthBounds = { min: 140, default: 170, max: 400 };

export const clampWidth = (width: number, bounds: WidthBounds) =>
  Math.round(Math.min(bounds.max, Math.max(bounds.min, width)));

export const clampSidebarWidth = (width: number) => clampWidth(width, SIDEBAR_WIDTH);

/** A stored width, kept within bounds; anything unreadable is the default. */
const readWidth = (value: unknown, bounds: WidthBounds) =>
  typeof value === 'number' && Number.isFinite(value) ? clampWidth(value, bounds) : bounds.default;

export const EMPTY_LAYOUT: Layout = { tabs: [], activeTabId: undefined, expandedIds: [] };

const isRecord = (value: unknown): value is Record<string, unknown> =>
  typeof value === 'object' && value !== null && !Array.isArray(value);

const isIds = (value: unknown): value is string[] =>
  Array.isArray(value) && value.every((item) => typeof item === 'string');

function toLayout(value: unknown): Layout | undefined {
  if (!isRecord(value) || !isIds(value.tabs)) {
    return undefined;
  }

  const { tabs } = value;

  return {
    tabs,
    activeTabId: tabs.find((id) => id === value.activeTabId) ?? tabs[0],
    expandedIds: isIds(value.expandedIds) ? value.expandedIds : [],
  };
}

/** Reads the stored JSON. Anything unreadable becomes an empty state. */
export function parseSaved(raw: string | undefined): Saved {
  let value: unknown;

  try {
    value = JSON.parse(raw ?? '');
  } catch {
    value = undefined;
  }

  const root = isRecord(value) ? value : {};
  const layouts: Record<string, Layout> = {};

  if (isRecord(root.layouts)) {
    for (const [id, layout] of Object.entries(root.layouts)) {
      const parsed = toLayout(layout);

      if (parsed) {
        layouts[id] = parsed;
      }
    }
  }

  return {
    workspaceId: typeof root.workspaceId === 'string' ? root.workspaceId : undefined,
    layouts,
    legacy: isRecord(root.layouts) ? undefined : toLayout(root),
    sidebarCollapsed: root.sidebarCollapsed === true,
    outlineCollapsed: root.outlineCollapsed === true,
    sidebarWidth: readWidth(root.sidebarWidth, SIDEBAR_WIDTH),
    outlineWidth: readWidth(root.outlineWidth, OUTLINE_WIDTH),
  };
}

/** The layout to show for a workspace. */
export function layoutFor(saved: Pick<Saved, 'layouts' | 'legacy'>, workspaceId: string): Layout {
  return saved.layouts[workspaceId] ?? saved.legacy ?? EMPTY_LAYOUT;
}

/** The workspace to show: the saved one if it still exists, else the first. */
export function pickWorkspace(savedId: string | undefined, ids: string[]): string | undefined {
  return ids.find((id) => id === savedId) ?? ids[0];
}
