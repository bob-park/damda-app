import { type KeyboardEvent, useEffect } from 'react';

import { usePageCreate, usePages } from '@/domain/pages/queries/pages';
import Icon from '@/shared/components/icon/Icon';
import { useI18n } from '@/shared/providers/i18n/I18nProvider';
import { useStore } from '@/shared/store/rootStore';
import { displayTitle } from '@/utils/pageTree';

import { listen } from '@tauri-apps/api/event';
import cx from 'classnames';

import PageIcon from './PageIcon';

/** Open pages as tabs. Middle-click or ⌘W closes one; `+` or ⌘N creates a page in a new tab. */
export default function TabBar() {
  // store
  const tabs = useStore((s) => s.tabs);
  const activeTabId = useStore((s) => s.activeTabId);
  const openPage = useStore((s) => s.openPage);
  const closeTab = useStore((s) => s.closeTab);
  const sidebarCollapsed = useStore((s) => s.sidebarCollapsed);
  const outlineCollapsed = useStore((s) => s.outlineCollapsed);
  const toggleOutline = useStore((s) => s.toggleOutline);

  // hooks
  const { t } = useI18n();

  // queries
  const { pages } = usePages();
  const { createPage } = usePageCreate({ onSuccess: (page) => openPage(page.id, true) });

  // useEffect
  useEffect(() => {
    const handleKeyDown = (e: KeyboardEvent | globalThis.KeyboardEvent) => {
      if (!e.metaKey || e.shiftKey || e.altKey) {
        return;
      }

      // `code` as well: with a Korean input source `key` can be the Hangul jamo.
      if (e.key === 'n' || e.code === 'KeyN') {
        e.preventDefault();
        createPage(undefined);
      } else if ((e.key === 'w' || e.code === 'KeyW') && activeTabId) {
        e.preventDefault();
        closeTab(activeTabId);
      }
    };

    window.addEventListener('keydown', handleKeyDown);

    return () => window.removeEventListener('keydown', handleKeyDown);
  }, [activeTabId, closeTab, createPage]);

  useEffect(() => {
    // With many tabs the list scrolls sideways; keep the active one in view.
    if (activeTabId) {
      // The wrapper, so the close button comes along.
      document
        .getElementById(`pagetab-${activeTabId}`)
        ?.parentElement?.scrollIntoView({ block: 'nearest', inline: 'nearest' });
    }
  }, [activeTabId, tabs.length]);

  useEffect(() => {
    // The tray's "New Page".
    const unlisten = listen('pages://new', () => createPage(undefined));

    return () => {
      void unlisten.then((fn) => fn());
    };
  }, [createPage]);

  // handle
  const handleKeyDown = (e: KeyboardEvent) => {
    const step = e.key === 'ArrowRight' ? 1 : e.key === 'ArrowLeft' ? -1 : 0;
    const index = activeTabId ? tabs.indexOf(activeTabId) : -1;

    if (!step || index < 0) {
      return;
    }

    e.preventDefault();

    const next = tabs[(index + step + tabs.length) % tabs.length];

    openPage(next);
    document.getElementById(`pagetab-${next}`)?.focus();
  };

  return (
    // The window has no title bar, so the bar's empty space drags the window. With the sidebar
    // collapsed the traffic lights reach past the rail: start the tabs to their right.
    <div
      data-tauri-drag-region
      className={cx('border-base-300 bg-base-200 flex h-9 shrink-0 items-end gap-1 border-b pr-2', {
        'pl-2': !sidebarCollapsed,
        'pl-11': sidebarCollapsed,
      })}
    >
      <div
        role="tablist"
        aria-label={t.nav.pages}
        className="flex min-w-0 [scrollbar-width:thin] items-end gap-1 overflow-x-auto"
        onKeyDown={handleKeyDown}
      >
        {tabs.map((id) => {
          const page = pages.find((item) => item.id === id);
          const selected = id === activeTabId;

          return (
            <div
              key={id}
              className={cx(
                'group motion-safe:animate-fade flex h-7.5 max-w-44 shrink-0 items-center rounded-t-lg border border-b-0 pr-1',
                {
                  'border-base-300 bg-base-100': selected,
                  'text-muted hover:bg-subtle border-transparent': !selected,
                },
              )}
              onAuxClick={(e) => {
                if (e.button === 1) {
                  closeTab(id);
                }
              }}
            >
              <button
                id={`pagetab-${id}`}
                type="button"
                role="tab"
                aria-selected={selected}
                aria-controls="page-panel"
                tabIndex={selected ? 0 : -1}
                className="flex h-full min-w-0 cursor-pointer items-center gap-1.5 pr-1 pl-2.5"
                onClick={() => openPage(id)}
              >
                {page?.icon && (
                  <span aria-hidden="true" className="flex shrink-0">
                    <PageIcon page={page} size={14} />
                  </span>
                )}
                <span className="truncate" title={displayTitle(page?.title ?? '', t.pages.untitled)}>
                  {displayTitle(page?.title ?? '', t.pages.untitled)}
                </span>
              </button>
              <button
                type="button"
                aria-label={t.pages.closeTab}
                title={t.pages.closeTab}
                tabIndex={selected ? 0 : -1}
                className={cx(
                  'text-muted hover:bg-subtle flex size-6 shrink-0 cursor-pointer items-center justify-center rounded-md',
                  { 'opacity-0 group-hover:opacity-100 focus-visible:opacity-100': !selected },
                )}
                onClick={() => closeTab(id)}
              >
                <Icon name="close" size={12} />
              </button>
            </div>
          );
        })}
      </div>
      <button
        type="button"
        aria-label={t.pages.newPage}
        title={t.pages.newPage}
        className="text-muted hover:bg-subtle mb-1 flex size-6 shrink-0 cursor-pointer items-center justify-center rounded-md"
        onClick={() => createPage(undefined)}
      >
        <Icon name="plus" size={14} />
      </button>
      <div className="h-full flex-1" data-tauri-drag-region />
      <button
        type="button"
        aria-label={t.outline.toggle}
        aria-pressed={!outlineCollapsed}
        title={t.outline.toggle}
        className={cx(
          'mb-1 hidden size-6 shrink-0 cursor-pointer items-center justify-center rounded-md min-[1000px]:flex',
          {
            'bg-accent-subtle text-primary': !outlineCollapsed,
            'text-muted hover:bg-subtle': outlineCollapsed,
          },
        )}
        onClick={toggleOutline}
      >
        <Icon name="outline" size={14} />
      </button>
    </div>
  );
}
