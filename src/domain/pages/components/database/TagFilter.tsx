import { useEffect, useId, useMemo, useRef, useState } from 'react';

import Icon from '@/shared/components/icon/Icon';
import { useI18n } from '@/shared/providers/i18n/I18nProvider';
import {
  type DatabaseDef,
  type Filter,
  type FilterOp,
  type PropertyDef,
  type RowLike,
  type TagFacet,
  type ViewDef,
  clearTags,
  otherFilters,
  tagFacets,
  toggleTag,
} from '@/utils/database';
import { tagStyle } from '@/utils/tagColors';

const CHIP = 'inline-flex h-[22px] min-w-0 items-center rounded-md px-1.5 text-[12px]';
const HEADING = 'text-muted flex h-7 shrink-0 items-center px-1.5 text-[11px]';

interface TagFilterProps {
  db: DatabaseDef;
  view: ViewDef;
  /** Every row of the database, unfiltered: the count beside a tag. */
  rows: RowLike[];
  onChange: (filters: Filter[]) => void;
}

/**
 * The filter of a view: the database's tags (options of its select and multi-select
 * properties), checked ones first. A row stays when it holds any checked tag of a property.
 */
export default function TagFilter({ db, view, rows, onChange }: TagFilterProps) {
  // ref
  const listRef = useRef<HTMLDivElement>(null);
  const searchRef = useRef<HTMLInputElement>(null);
  // A checked tag moves to the top group; its checkbox takes the focus back there, without
  // scrolling a long list away from where the next tag is.
  const refocusRef = useRef<string>(undefined);

  // state
  // Local, never saved: saving on each keystroke would fight the typing (and Hangul composition).
  const [search, setSearch] = useState('');

  // hooks
  const { t } = useI18n();
  const baseId = useId();

  // useEffect
  useEffect(() => {
    if (refocusRef.current) {
      listRef.current
        ?.querySelector<HTMLElement>(`[data-tag="${CSS.escape(refocusRef.current)}"]`)
        ?.focus({ preventScroll: true });
      refocusRef.current = undefined;
    }
  }, [view.filters]);

  // handle
  const describe = (property: PropertyDef, filter: Filter) =>
    [
      property.name,
      t.database.ops[filter.op as FilterOp] ?? filter.op,
      property.options?.find((option) => option.id === filter.value)?.name ?? filter.value,
    ]
      .filter(Boolean)
      .join(' · ');

  /** A button that removes itself would drop the focus, and Escape with it: the search takes it. */
  const handleRemove = (filters: Filter[]) => {
    searchRef.current?.focus();
    onChange(filters);
  };

  /** `withProperty`: among the checked tags, where two properties can hold the same name. */
  const renderFacet = (facet: TagFacet, withProperty: boolean) => {
    const key = `${facet.propertyId}:${facet.optionId}`;
    const countId = `${baseId}-count-${key}`;
    const propertyId = `${baseId}-property-${key}`;

    return (
      <label
        key={key}
        className="hover:bg-subtle flex h-8 shrink-0 cursor-pointer items-center gap-2 rounded-lg px-1.5"
      >
        <input
          type="checkbox"
          data-tag={key}
          className="accent-primary shrink-0"
          // The name alone: read with the count beside it, a tag "v" with 12 rows is "v12".
          aria-label={facet.name}
          aria-describedby={withProperty ? `${propertyId} ${countId}` : countId}
          checked={facet.selected}
          onChange={() => {
            refocusRef.current = key;
            onChange(toggleTag(db, view, facet.propertyId, facet.optionId));
          }}
        />
        <span className={CHIP} style={tagStyle(facet.color)} title={facet.name}>
          <span className="truncate">{facet.name}</span>
        </span>
        {withProperty && (
          <span id={propertyId} className="text-muted shrink-0 text-[11px]">
            {facet.propertyName}
          </span>
        )}
        <span id={countId} className="text-muted ml-auto shrink-0 pl-2 text-[12px] tabular-nums">
          {facet.count}
        </span>
      </label>
    );
  };

  // memorize
  // Counting is options × rows: not on every keystroke of the search.
  const facets = useMemo(() => tagFacets(db, view, rows), [db, view, rows]);
  const others = otherFilters(db, view);
  const needle = search.trim().toLowerCase();
  const shown = facets.filter((facet) => facet.name.toLowerCase().includes(needle));
  const checked = shown.filter((facet) => facet.selected);
  const checkedCount = facets.filter((facet) => facet.selected).length;
  const groups = db.properties.flatMap((property) => {
    const items = shown.filter((facet) => facet.propertyId === property.id && !facet.selected);

    return items.length > 0 ? [{ id: property.id, name: property.name, items }] : [];
  });
  const severalProperties = new Set(facets.map((facet) => facet.propertyId)).size > 1;
  const nothingFound = facets.length > 0 && shown.length === 0;

  return (
    <>
      {facets.length > 0 && (
        <input
          ref={searchRef}
          type="text"
          // Focus starts inside the popover, so Escape closes it however it was opened.
          autoFocus
          aria-label={t.database.tagSearch}
          placeholder={t.database.tagSearch}
          maxLength={200}
          className="border-base-300 bg-base-100 placeholder:text-muted h-8 w-full shrink-0 rounded-lg border px-2 -outline-offset-1 select-text"
          value={search}
          onChange={(e) => setSearch(e.target.value)}
        />
      )}
      {others.map(({ index, filter, property }) => (
        <div key={index} className="flex h-7 shrink-0 items-center gap-1 pl-1.5">
          <span className="text-muted min-w-0 flex-1 truncate text-[12px]" title={describe(property, filter)}>
            {describe(property, filter)}
          </span>
          <button
            type="button"
            aria-label={`${t.database.removeFilter}: ${describe(property, filter)}`}
            title={t.database.removeFilter}
            className="text-muted hover:bg-subtle flex size-6 shrink-0 cursor-pointer items-center justify-center rounded-md"
            onClick={() => handleRemove(view.filters.filter((_, i) => i !== index))}
          >
            <Icon name="close" size={12} />
          </button>
        </div>
      ))}
      {facets.length === 0 && <p className="text-muted px-1.5 py-1">{t.database.noTags}</p>}
      {nothingFound && <p className="text-muted px-1.5 py-1">{t.database.noTagMatch}</p>}
      {/* Always there, so a search that ends with nothing is announced. */}
      <span role="status" className="sr-only">
        {nothingFound ? t.database.noTagMatch : ''}
      </span>
      <div
        ref={listRef}
        className="flex max-h-[min(320px,calc(100vh-14rem))] flex-col overflow-y-auto overscroll-contain empty:hidden"
      >
        {checkedCount > 0 && (
          <div role="group" aria-label={t.database.tagsSelected(checkedCount)} className="flex flex-col">
            <div className={HEADING}>
              <span className="flex-1">{t.database.tagsSelected(checkedCount)}</span>
              <button
                type="button"
                className="text-primary hover:bg-subtle cursor-pointer rounded-md px-1.5 py-0.5"
                onClick={() => handleRemove(clearTags(db, view))}
              >
                {t.database.clearTags}
              </button>
            </div>
            {checked.map((facet) => renderFacet(facet, severalProperties))}
          </div>
        )}
        {groups.map((group) => (
          <div key={group.id} role="group" aria-label={group.name} className="flex flex-col">
            <p className={HEADING}>{group.name}</p>
            {group.items.map((facet) => renderFacet(facet, false))}
          </div>
        ))}
      </div>
    </>
  );
}
