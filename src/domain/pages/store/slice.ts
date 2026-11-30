import type { PagesState } from '@/domain/pages/store/pages.state';
import type { BoundState } from '@/shared/store/rootStore';
import { closeTab, openTab, pruneTabs } from '@/utils/tabs';
import {
  EMPTY_LAYOUT,
  type Layout,
  OUTLINE_WIDTH,
  type Saved,
  clampSidebarWidth,
  clampWidth,
  layoutFor,
  parseSaved,
} from '@/utils/workspaceLayout';

import type { SlicePattern } from 'zustand';

const STORAGE_KEY = 'damda.workspace';

function load(): Saved {
  try {
    return parseSaved(localStorage.getItem(STORAGE_KEY) ?? undefined);
  } catch {
    return parseSaved(undefined);
  }
}

const createPagesSlice: SlicePattern<PagesState, BoundState> = (set, get) => {
  // The layouts of the workspaces that are not on screen; the visible one lives in the state.
  const saved = load();

  const save = () => {
    const {
      workspaceId,
      tabs,
      activeTabId,
      expandedIds,
      sidebarCollapsed,
      outlineCollapsed,
      sidebarWidth,
      outlineWidth,
    } = get();

    if (workspaceId) {
      saved.layouts[workspaceId] = { tabs, activeTabId, expandedIds };
    }

    try {
      localStorage.setItem(
        STORAGE_KEY,
        JSON.stringify({
          workspaceId,
          layouts: saved.layouts,
          sidebarCollapsed,
          outlineCollapsed,
          sidebarWidth,
          outlineWidth,
        }),
      );
    } catch {
      // Storage can be full or blocked; the layout then simply isn't restored next time.
    }
  };

  /** Applies `recipe` to the draft, then persists the layout. */
  const update = (recipe: (state: PagesState) => void, action: string) => {
    set(recipe, false, `pages/${action}`);
    save();
  };

  const initial: Layout = saved.workspaceId ? layoutFor(saved, saved.workspaceId) : EMPTY_LAYOUT;

  const setTabs = (state: PagesState, next: { tabs: string[]; activeId?: string }) => {
    state.tabs = next.tabs;
    state.activeTabId = next.activeId;
  };

  return {
    workspaceId: saved.workspaceId,
    ...initial,
    sidebarCollapsed: saved.sidebarCollapsed,
    outlineCollapsed: saved.outlineCollapsed,
    sidebarWidth: saved.sidebarWidth,
    outlineWidth: saved.outlineWidth,
    setWorkspace: (id) => {
      if (get().workspaceId === id) {
        return;
      }

      // Keep what the old workspace had open before showing the new one.
      save();

      const layout = layoutFor(saved, id);

      // A layout from before workspaces existed belongs to the first workspace shown.
      saved.legacy = undefined;
      update((state) => {
        state.workspaceId = id;
        state.tabs = layout.tabs;
        state.activeTabId = layout.activeTabId;
        state.expandedIds = layout.expandedIds;
      }, 'setWorkspace');
    },
    openPage: (id, newTab = false) =>
      update(
        (state) => setTabs(state, openTab({ tabs: state.tabs, activeId: state.activeTabId }, id, newTab)),
        'openPage',
      ),
    closeTab: (id) =>
      update((state) => setTabs(state, closeTab({ tabs: state.tabs, activeId: state.activeTabId }, id)), 'closeTab'),
    pruneTabs: (existing) =>
      update((state) => {
        const ids = new Set(existing);

        setTabs(state, pruneTabs({ tabs: state.tabs, activeId: state.activeTabId }, ids));
        state.expandedIds = state.expandedIds.filter((id) => ids.has(id));
      }, 'pruneTabs'),
    toggleExpanded: (id) =>
      update((state) => {
        state.expandedIds = state.expandedIds.includes(id)
          ? state.expandedIds.filter((item) => item !== id)
          : [...state.expandedIds, id];
      }, 'toggleExpanded'),
    expand: (ids) =>
      update((state) => {
        state.expandedIds = [...new Set([...state.expandedIds, ...ids])];
      }, 'expand'),
    forgetWorkspace: (id) => {
      delete saved.layouts[id];
      save();
    },
    search: undefined,
    // Not persisted: `set` directly, the layout did not change.
    openSearch: (tagName) =>
      set(
        (state) => {
          state.search = { tagNames: tagName ? [tagName] : [] };
        },
        false,
        'pages/openSearch',
      ),
    closeSearch: () =>
      set(
        (state) => {
          state.search = undefined;
        },
        false,
        'pages/closeSearch',
      ),
    toggleSearchTag: (tagName) =>
      set(
        (state) => {
          if (state.search) {
            const { tagNames } = state.search;

            state.search.tagNames = tagNames.includes(tagName)
              ? tagNames.filter((id) => id !== tagName)
              : [...tagNames, tagName];
          }
        },
        false,
        'pages/toggleSearchTag',
      ),
    sidebarView: 'pages',
    // Picking the view that is already showing hides the sidebar; anything else shows that view.
    showSidebar: (view) =>
      update((state) => {
        state.sidebarCollapsed = !state.sidebarCollapsed && state.sidebarView === view;
        state.sidebarView = view;
      }, 'showSidebar'),
    toggleSidebar: () =>
      update((state) => {
        state.sidebarCollapsed = !state.sidebarCollapsed;
      }, 'toggleSidebar'),
    setSidebarWidth: (width) =>
      update((state) => {
        state.sidebarWidth = clampSidebarWidth(width);
      }, 'setSidebarWidth'),
    setOutlineWidth: (width) =>
      update((state) => {
        state.outlineWidth = clampWidth(width, OUTLINE_WIDTH);
      }, 'setOutlineWidth'),
    toggleOutline: () =>
      update((state) => {
        state.outlineCollapsed = !state.outlineCollapsed;
      }, 'toggleOutline'),
  };
};

export default createPagesSlice;
