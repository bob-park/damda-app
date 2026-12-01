import { type ReactNode, useRef, useState } from 'react';

import Icon from '@/shared/components/icon/Icon';
import useDismiss from '@/shared/hooks/useDismiss';
import { useI18n } from '@/shared/providers/i18n/I18nProvider';
import {
  type DatabaseDef,
  type PropertyType,
  type RowLike,
  type ViewDef,
  otherFilters,
  tagFacets,
} from '@/utils/database';

import TagFilter from './TagFilter';

const BUTTON = 'text-muted hover:bg-subtle flex h-7 cursor-pointer items-center gap-1 rounded-lg px-2';
const FIELD = 'border-base-300 bg-base-100 h-7 min-w-0 rounded-md border px-1.5 text-[12px] select-text';
const TYPES: PropertyType[] = ['text', 'date', 'select', 'multiSelect', 'checkbox', 'url'];

/** A toolbar button with a popover that closes on an outside press or Escape. */
function Popover({ label, count, children }: { label: string; count?: number; children: ReactNode }) {
  // ref
  const rootRef = useRef<HTMLDivElement>(null);
  const buttonRef = useRef<HTMLButtonElement>(null);

  // state
  const [open, setOpen] = useState(false);

  // hooks
  useDismiss([rootRef], open, () => setOpen(false));

  return (
    <div
      ref={rootRef}
      onKeyDown={(e) => {
        if (e.key === 'Escape' && open) {
          e.stopPropagation();
          setOpen(false);
          buttonRef.current?.focus();
        }
      }}
    >
      <button
        ref={buttonRef}
        type="button"
        aria-haspopup="dialog"
        aria-expanded={open}
        className={BUTTON}
        onClick={() => setOpen((v) => !v)}
      >
        {label}
        {/* The space is for the accessible name ("Filter 2"); the gap draws the distance. */}
        {count ? <span className="text-primary font-semibold tabular-nums"> {count}</span> : undefined}
      </button>
      {open && (
        <div
          role="dialog"
          aria-label={label}
          className="border-base-300 bg-card motion-safe:animate-pop absolute top-full right-0 z-20 mt-1 flex w-[340px] max-w-full origin-top-right flex-col gap-1.5 rounded-xl border p-2 shadow-lg"
        >
          {children}
        </div>
      )}
    </div>
  );
}

interface ViewToolbarProps {
  db: DatabaseDef;
  view: ViewDef;
  /** Every row of the database, unfiltered: the filter list counts them per tag. */
  rows: RowLike[];
  onViewChange: (change: Partial<Omit<ViewDef, 'id'>>) => void;
  onAddProperty: (type: PropertyType) => void;
  onNewRow: () => void;
}

/** Tag filter, sort, grouping and visible properties of the current view, and "New row". */
export default function ViewToolbar({ db, view, rows, onViewChange, onAddProperty, onNewRow }: ViewToolbarProps) {
  // hooks
  const { t } = useI18n();

  // handle
  const selects = db.properties.filter((item) => item.type === 'select');

  const setSort = (index: number, change: Partial<ViewDef['sorts'][number]>) =>
    onViewChange({ sorts: view.sorts.map((sort, i) => (i === index ? { ...sort, ...change } : sort)) });

  return (
    // `relative` here, not on each button: a popover hangs from the toolbar's right edge and
    // so never starts left of the pane in a narrow window.
    <div className="relative flex flex-wrap items-center justify-end gap-1">
      <Popover
        label={t.database.filter}
        count={tagFacets(db, view, []).filter((facet) => facet.selected).length + otherFilters(db, view).length}
      >
        <TagFilter db={db} view={view} rows={rows} onChange={(filters) => onViewChange({ filters })} />
      </Popover>
      <Popover label={t.database.sort} count={view.sorts.length}>
        {view.sorts.map((sort, i) => (
          <div key={i} className="flex items-center gap-1">
            <select
              aria-label={t.database.property}
              className={`${FIELD} flex-1`}
              value={sort.propertyId}
              onChange={(e) => setSort(i, { propertyId: e.target.value })}
            >
              {db.properties.map((item) => (
                <option key={item.id} value={item.id}>
                  {item.name}
                </option>
              ))}
            </select>
            <select
              aria-label={t.database.direction}
              className={`${FIELD} w-28`}
              value={sort.direction}
              onChange={(e) => setSort(i, { direction: e.target.value === 'desc' ? 'desc' : 'asc' })}
            >
              <option value="asc">{t.database.ascending}</option>
              <option value="desc">{t.database.descending}</option>
            </select>
            <button
              type="button"
              aria-label={t.database.removeSort}
              title={t.database.removeSort}
              className="text-muted hover:bg-subtle flex size-6 shrink-0 cursor-pointer items-center justify-center rounded-md"
              onClick={() => onViewChange({ sorts: view.sorts.filter((_, index) => index !== i) })}
            >
              <Icon name="close" size={12} />
            </button>
          </div>
        ))}
        <button
          type="button"
          className={BUTTON}
          onClick={() =>
            onViewChange({ sorts: [...view.sorts, { propertyId: db.properties[0]?.id ?? 'title', direction: 'asc' }] })
          }
        >
          <Icon name="plus" size={12} />
          {t.database.addSort}
        </button>
      </Popover>
      {view.type !== 'table' && (
        <label className="text-muted flex h-7 items-center gap-1 px-1">
          {t.database.group}
          <select
            className={`${FIELD} w-28`}
            value={view.groupBy ?? ''}
            onChange={(e) => onViewChange({ groupBy: e.target.value || undefined })}
          >
            <option value="">{t.database.none}</option>
            {selects.map((item) => (
              <option key={item.id} value={item.id}>
                {item.name}
              </option>
            ))}
          </select>
        </label>
      )}
      <Popover label={t.database.properties}>
        {db.properties.map((item) => (
          <label key={item.id} className="hover:bg-subtle flex h-7 cursor-pointer items-center gap-2 rounded-lg px-1.5">
            <input
              type="checkbox"
              className="accent-primary"
              checked={view.visible.includes(item.id)}
              disabled={item.type === 'title'}
              onChange={(e) =>
                onViewChange({
                  visible: e.target.checked ? [...view.visible, item.id] : view.visible.filter((id) => id !== item.id),
                })
              }
            />
            <span className="min-w-0 flex-1 truncate" title={item.name}>
              {item.name}
            </span>
            <span className="text-muted text-[11px]">{t.database.types[item.type as PropertyType] ?? item.type}</span>
          </label>
        ))}
        <div className="border-divider my-0.5 border-t" role="separator" />
        <p className="text-muted px-1.5 text-[12px]">{t.database.addProperty}</p>
        <div className="flex flex-wrap gap-1">
          {TYPES.map((type) => (
            <button key={type} type="button" className={`${BUTTON} bg-subtle`} onClick={() => onAddProperty(type)}>
              {t.database.types[type]}
            </button>
          ))}
        </div>
      </Popover>
      <button
        type="button"
        className="bg-accent-subtle text-primary flex h-7 cursor-pointer items-center gap-1 rounded-lg px-2.5 font-semibold"
        onClick={onNewRow}
      >
        <Icon name="plus" size={12} />
        {t.database.newRow}
      </button>
    </div>
  );
}
