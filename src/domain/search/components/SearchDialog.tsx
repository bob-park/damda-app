import { type KeyboardEvent, useEffect, useRef, useState } from 'react';

import PageIcon from '@/domain/pages/components/PageIcon';
import type { RowTag } from '@/domain/search/apis/search.dto';
import { useSearch, useSearchTags } from '@/domain/search/queries/search';
import { useI18n } from '@/shared/providers/i18n/I18nProvider';
import { useStore } from '@/shared/store/rootStore';
import { displayTitle } from '@/utils/pageTree';
import { matchingTags } from '@/utils/searchTags';
import { tagStyle } from '@/utils/tagColors';

import cx from 'classnames';

const DEBOUNCE_MS = 150;

/** A tag as a small colored pill (decorative inside a labelled control). */
function Chip({ tag }: { tag: RowTag }) {
  return (
    <span
      style={tagStyle(tag.color)}
      className="inline-flex h-[22px] max-w-40 shrink-0 items-center truncate rounded-md px-1.5 text-[12px]"
    >
      {tag.name}
    </span>
  );
}

/**
 * The one search of the app (⌘K, the rail button, the sidebar field). Finds pages of the current
 * workspace by title, body and cell values, narrowed by the tags chosen under the input. A tag
 * is a multi-select option name of any database; tags whose name matches the text are results
 * too, and choosing one narrows the search to it.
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
  const toggleSearchTag = useStore((s) => s.toggleSearchTag);
  const openPage = useStore((s) => s.openPage);

  // hooks
  const { t } = useI18n();

  // queries
  const tagNames = search?.tagNames ?? [];
  const { tags } = useSearchTags(search !== undefined);
  const { hits } = useSearch(query, tagNames);

  // memorize
  // Tags answer at once (they are already here); pages after the typing pause.
  const tagHits = matchingTags(tags, text);
  const total = tagHits.length + hits.length;
  const index = Math.min(active, Math.max(total - 1, 0));
  const optionId = (i: number) =>
    i < tagHits.length
      ? `search-tag-${tagHits[i].name}`
      : hits[i - tagHits.length]
        ? `search-hit-${hits[i - tagHits.length].page.id}`
        : undefined;
  const activeId = optionId(index);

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

  /** Narrows the search to the tag and starts over with an empty field. */
  const handleChooseTag = (name: string) => {
    if (!tagNames.includes(name)) {
      toggleSearchTag(name);
    }

    setText('');
    setQuery('');
    setActive(0);
  };

  const handleKeyDown = (e: KeyboardEvent) => {
    if (e.key === 'ArrowDown' || e.key === 'ArrowUp') {
      e.preventDefault();
      setActive((index + (e.key === 'ArrowDown' ? 1 : -1) + total) % Math.max(total, 1));
    } else if (e.key === 'Enter' && !e.nativeEvent.isComposing && index < total) {
      e.preventDefault();

      if (index < tagHits.length) {
        handleChooseTag(tagHits[index].name);
      } else {
        handleOpen(hits[index - tagHits.length].page.id, e.metaKey);
      }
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
          {tags.length > 0 && (
            <div
              role="group"
              aria-label={t.search.tags}
              className="border-divider flex shrink-0 flex-wrap gap-1 border-b px-4 py-2"
            >
              {tags.map((tag) => {
                const on = tagNames.includes(tag.name);

                return (
                  <button
                    key={tag.name}
                    type="button"
                    aria-pressed={on}
                    aria-label={on ? t.search.tagOn(tag.name) : t.search.tagOff(tag.name)}
                    title={tag.name}
                    className={cx('cursor-pointer rounded-md', { 'outline-primary outline-2': on })}
                    onClick={() => toggleSearchTag(tag.name)}
                  >
                    <Chip tag={tag} />
                  </button>
                );
              })}
            </div>
          )}
          <ul
            id="search-results"
            role="listbox"
            aria-label={t.search.results}
            className="min-h-0 overflow-y-auto p-1.5"
          >
            {tagHits.length > 0 && (
              <li role="presentation" className="text-muted px-2.5 pt-1 pb-0.5 text-[11px] font-semibold">
                {t.search.tagResults}
              </li>
            )}
            {tagHits.map((tag, i) => (
              <li
                key={tag.name}
                id={`search-tag-${tag.name}`}
                role="option"
                aria-selected={i === index}
                aria-label={t.search.tagOff(tag.name)}
                className={cx('flex cursor-pointer items-center gap-2.5 rounded-lg px-2.5 py-1.5', {
                  'bg-accent-subtle': i === index,
                })}
                onMouseMove={() => setActive(i)}
                onClick={() => handleChooseTag(tag.name)}
              >
                <Chip tag={tag} />
                <span className={cx('text-[12px]', i === index ? 'text-base-content' : 'text-muted')}>
                  {tagNames.includes(tag.name) ? t.search.tagChosen : t.search.tagNarrow}
                </span>
              </li>
            ))}
            {tagHits.length > 0 && hits.length > 0 && (
              <li role="presentation" className="text-muted px-2.5 pt-2 pb-0.5 text-[11px] font-semibold">
                {t.search.pageResults}
              </li>
            )}
            {hits.map((hit, n) => {
              const i = tagHits.length + n;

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
              {query.trim() === '' && tagNames.length === 0 ? t.search.hint : t.search.empty(query.trim())}
            </p>
          )}
        </div>
      )}
    </dialog>
  );
}
