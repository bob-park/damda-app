import type { PagesState } from '@/domain/pages/store/pages.state';
import type { BoundState } from '@/shared/store/rootStore';
import { closeTab, openTab, pruneTabs } from '@/utils/tabs';

import type { SlicePattern } from 'zustand';

const STORAGE_KEY = 'damda.workspace';

type Saved = Pick<PagesState, 'tabs' | 'activeTabId' | 'expandedIds' | 'sidebarCollapsed' | 'outlineCollapsed'>;

const isIds = (value: unknown): value is string[] =>
  Array.isArray(value) && value.every((item) => typeof item === 'string');

function load(): Saved {
  try {
    const saved = JSON.parse(localStorage.getItem(STORAGE_KEY) ?? '{}') as Partial<Saved>;
    const tabs = isIds(saved.tabs) ? saved.tabs : [];

    return {
      tabs,
      activeTabId: tabs.find((id) => id === saved.activeTabId) ?? tabs[0],
      expandedIds: isIds(saved.expandedIds) ? saved.expandedIds : [],
      sidebarCollapsed: saved.sidebarCollapsed === true,
      outlineCollapsed: saved.outlineCollapsed === true,
    };
  } catch {
    return { tabs: [], expandedIds: [], sidebarCollapsed: false, outlineCollapsed: false };
  }
}

function save({ tabs, activeTabId, expandedIds, sidebarCollapsed, outlineCollapsed }: Saved) {
  try {
    localStorage.setItem(
      STORAGE_KEY,
      JSON.stringify({ tabs, activeTabId, expandedIds, sidebarCollapsed, outlineCollapsed }),
    );
  } catch {
    // Storage can be full or blocked; the layout then simply isn't restored next time.
  }
}

const createPagesSlice: SlicePattern<PagesState, BoundState> = (set, get) => {
  /** Applies `recipe` to the draft, then persists the layout. */
  const update = (recipe: (state: PagesState) => void, action: string) => {
    set(recipe, false, `pages/${action}`);
    save(get());
  };

  const setTabs = (state: PagesState, next: { tabs: string[]; activeId?: string }) => {
    state.tabs = next.tabs;
    state.activeTabId = next.activeId;
  };

  return {
    ...load(),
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
    toggleSidebar: () =>
      update((state) => {
        state.sidebarCollapsed = !state.sidebarCollapsed;
      }, 'toggleSidebar'),
    toggleOutline: () =>
      update((state) => {
        state.outlineCollapsed = !state.outlineCollapsed;
      }, 'toggleOutline'),
  };
};

export default createPagesSlice;
