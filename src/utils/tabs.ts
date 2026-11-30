/** Page ids, left to right. */
export interface TabsState {
  tabs: string[];
  activeId?: string;
}

/** Already open → activate it. newTab → append and activate. Otherwise replace the active tab in place. */
export function openTab(state: TabsState, id: string, newTab: boolean): TabsState {
  if (state.tabs.includes(id)) {
    return { tabs: state.tabs, activeId: id };
  }

  const activeIndex = state.activeId === undefined ? -1 : state.tabs.indexOf(state.activeId);

  if (newTab || activeIndex < 0) {
    return { tabs: [...state.tabs, id], activeId: id };
  }

  return { tabs: state.tabs.map((tab, i) => (i === activeIndex ? id : tab)), activeId: id };
}

/** Closing the active tab activates its right neighbour, else its left, else nothing. */
export function closeTab(state: TabsState, id: string): TabsState {
  const index = state.tabs.indexOf(id);

  if (index < 0) {
    return state;
  }

  const tabs = state.tabs.filter((tab) => tab !== id);
  const activeId = state.activeId === id ? (tabs[index] ?? tabs[index - 1]) : state.activeId;

  return { tabs, activeId };
}

/** Drops tabs whose id is not in `existing`; fixes activeId the same way closeTab does. */
export function pruneTabs(state: TabsState, existing: Set<string>): TabsState {
  return state.tabs.filter((tab) => !existing.has(tab)).reduce(closeTab, state);
}
