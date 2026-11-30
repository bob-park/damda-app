import { type KeyboardEvent, useEffect, useRef, useState } from 'react';

import PageIcon from '@/domain/pages/components/PageIcon';
import { useSearch } from '@/domain/search/queries/search';
import { useI18n } from '@/shared/providers/i18n/I18nProvider';
import { useStore } from '@/shared/store/rootStore';
import { displayTitle } from '@/utils/pageTree';

import cx from 'classnames';

const DEBOUNCE_MS = 150;
// Pages no longer carry tags (they are database columns now), so search never narrows by one.
const NO_TAGS: string[] = [];

/**
 * The one search of the app (⌘K, the rail button, the sidebar field). Finds pages of the current
 * workspace by title and body.
 */
export default function SearchDialog() {
  // ref
  const dialogRef = useRef<HTMLDialogElement>(null);

  // state
  const [text, setText] = useState('');
  const [query, setQuery] = useState('');
  const [active, setActive] = useState(0);

  // store
  const search = useStore((s) => s.search);
  const closeSearch = useStore((s) => s.closeSearch);
  const openPage = useStore((s) => s.openPage);

  // hooks
  const { t } = useI18n();

  // queries
  const { hits } = useSearch(query, NO_TAGS);

  // memorize
  const total = hits.length;
  const index = Math.min(active, Math.max(total - 1, 0));
  const activeId = hits[index] ? `search-hit-${hits[index].page.id}` : undefined;

  // useEffect
  useEffect(() => {
    const dialog = dialogRef.current;

    if (search && !dialog?.open) {
      dialog?.showModal();
    } else if (!search && dialog?.open) {
      dialog.close();
    }
  }, [search]);

  useEffect(() => {
    // Keep the highlighted result in view while the arrow keys move through a long list.
    if (activeId) {
      document.getElementById(activeId)?.scrollIntoView({ block: 'nearest' });
    }
  }, [activeId]);

  useEffect(() => {
    // Wait for a pause in typing before asking.
    const timer = setTimeout(() => setQuery(text), DEBOUNCE_MS);

    return () => clearTimeout(timer);
  }, [text]);

  // handle

  const handleClose = () => {
    setText('');
    setQuery('');
    setActive(0);
    closeSearch();
  };

  const handleOpen = (id: string, newTab: boolean) => {
    openPage(id, newTab);
    handleClose();
  };

  const handleKeyDown = (e: KeyboardEvent) => {
    if (e.key === 'ArrowDown' || e.key === 'ArrowUp') {
      e.preventDefault();
      setActive((index + (e.key === 'ArrowDown' ? 1 : -1) + total) % Math.max(total, 1));
    } else if (e.key === 'Enter' && !e.nativeEvent.isComposing && hits[index]) {
      e.preventDefault();
      handleOpen(hits[index].page.id, e.metaKey);
    }
  };

  return (
    <dialog
      ref={dialogRef}
      aria-label={t.search.title}
      className="border-base-300 bg-card text-base-content motion-safe:animate-dialog motion-safe:backdrop:animate-fade mx-auto mt-[12vh] w-[560px] max-w-[calc(100vw-48px)] rounded-xl border p-0 shadow-lg backdrop:bg-black/30"
      onCancel={(e) => {
        e.preventDefault();
        handleClose();
      }}
      onClick={(e) => {
        // A click on the backdrop lands on the dialog element itself.
        if (e.target === e.currentTarget) {
          handleClose();
        }
      }}
    >
      {search && (
        <div className="flex max-h-[70vh] flex-col">
          <input
            autoFocus
            role="combobox"
            aria-expanded={total > 0}
            aria-controls="search-results"
            aria-activedescendant={activeId}
            aria-label={t.search.placeholder}
            placeholder={t.search.placeholder}
            value={text}
            // Rounded like the dialog's inner corner (12px radius minus its 1px border), so the focus
            // ring follows the curve instead of being cut off by it.
            className="border-divider h-12 shrink-0 rounded-t-[11px] border-b bg-transparent px-4 text-[15px] -outline-offset-2 select-text"
            onChange={(e) => {
              setText(e.target.value);
              setActive(0);
            }}
            onKeyDown={handleKeyDown}
          />
          <ul
            id="search-results"
            role="listbox"
            aria-label={t.search.results}
            className="min-h-0 overflow-y-auto p-1.5"
          >
            {hits.map((hit, i) => {
              return (
                <li
                  key={hit.page.id}
                  id={`search-hit-${hit.page.id}`}
                  role="option"
                  aria-selected={i === index}
                  className={cx('flex cursor-pointer items-start gap-2.5 rounded-lg px-2.5 py-2', {
                    'bg-accent-subtle': i === index,
                  })}
                  onMouseMove={() => setActive(i)}
                  onClick={(e) => handleOpen(hit.page.id, e.metaKey)}
                >
                  <span className="flex h-5 w-5 shrink-0 items-center justify-center" aria-hidden="true">
                    <PageIcon page={hit.page} size={15} />
                  </span>
                  <span className="flex min-w-0 flex-1 flex-col">
                    <span className="truncate font-semibold" title={displayTitle(hit.page.title, t.pages.untitled)}>
                      {displayTitle(hit.page.title, t.pages.untitled)}
                    </span>
                    {hit.snippet && (
                      // Muted text falls under 4.5:1 on the selected row's tint.
                      <span
                        title={hit.snippet}
                        className={cx('truncate text-[12px]', i === index ? 'text-base-content' : 'text-muted')}
                      >
                        {hit.snippet}
                      </span>
                    )}
                  </span>
                </li>
              );
            })}
          </ul>
          {total === 0 && (
            <p className="text-muted px-4 pt-1 pb-4">
              {query.trim() === '' ? t.search.hint : t.search.empty(query.trim())}
            </p>
          )}
        </div>
      )}
    </dialog>
  );
}
