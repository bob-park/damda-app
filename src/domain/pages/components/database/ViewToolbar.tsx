import { type ReactNode, useRef, useState } from 'react';

import Icon from '@/shared/components/icon/Icon';
import useDismiss from '@/shared/hooks/useDismiss';
import { useI18n } from '@/shared/providers/i18n/I18nProvider';
import { type DatabaseDef, type FilterOp, type PropertyType, type ViewDef, opsFor } from '@/utils/database';

const BUTTON = 'text-muted hover:bg-subtle flex h-7 cursor-pointer items-center gap-1 rounded-lg px-2';
const FIELD = 'border-base-300 bg-base-100 h-7 min-w-0 rounded-md border px-1.5 text-[12px] select-text';
const TYPES: PropertyType[] = ['text', 'date', 'select', 'multiSelect', 'checkbox', 'url'];
const NO_VALUE: string[] = ['isEmpty', 'isNotEmpty', 'checked', 'unchecked'];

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
        {count ? <span className="text-primary font-semibold">{count}</span> : undefined}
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

/**
 * The value of a filter. It keeps its own draft and saves when the user leaves it or presses
 * Enter: saving the whole definition on every keystroke would fight the typing (and break
 * Hangul composition) while the save round-trips.
 */
function ValueField({
  type,
  label,
  value,
  onSave,
}: {
  type: string;
  label: string;
  value: string;
  onSave: (v: string) => void;
}) {
  // state
  const [draft, setDraft] = useState<string>();

  return (
    <input
      type={type}
      aria-label={label}
      placeholder={label}
      maxLength={200}
      className={`${FIELD} flex-1`}
      value={draft ?? value}
      onChange={(e) => {
        // A date is picked, not typed: save it at once.
        if (type === 'date') {
          onSave(e.target.value);
        } else {
          setDraft(e.target.value);
        }
      }}
      onBlur={() => {
        if (draft !== undefined && draft !== value) {
          onSave(draft);
        }

        setDraft(undefined);
      }}
      onKeyDown={(e) => {
        if (e.key === 'Enter' && !e.nativeEvent.isComposing) {
          e.currentTarget.blur();
        }
      }}
    />
  );
}

interface ViewToolbarProps {
  db: DatabaseDef;
  /** The workspace's tags, to filter the tags property by. */
  tags: { id: string; name: string }[];
  view: ViewDef;
  onViewChange: (change: Partial<Omit<ViewDef, 'id'>>) => void;
  onAddProperty: (type: PropertyType) => void;
  onNewRow: () => void;
}

/** Filter, sort, grouping and visible properties of the current view, and "New row". */
export default function ViewToolbar({ db, tags, view, onViewChange, onAddProperty, onNewRow }: ViewToolbarProps) {
  // hooks
  const { t } = useI18n();

  // handle
  const property = (id: string) => db.properties.find((item) => item.id === id);
  const selects = db.properties.filter((item) => item.type === 'select');

  const setFilter = (index: number, change: Partial<ViewDef['filters'][number]>) =>
    onViewChange({ filters: view.filters.map((filter, i) => (i === index ? { ...filter, ...change } : filter)) });

  const setSort = (index: number, change: Partial<ViewDef['sorts'][number]>) =>
    onViewChange({ sorts: view.sorts.map((sort, i) => (i === index ? { ...sort, ...change } : sort)) });

  return (
    // `relative` here, not on each button: a popover hangs from the toolbar's right edge and
    // so never starts left of the pane in a narrow window.
    <div className="relative flex flex-wrap items-center justify-end gap-1">
      <Popover label={t.database.filter} count={view.filters.length}>
        {view.filters.map((filter, i) => {
          const target = property(filter.propertyId);
          const ops = opsFor(target?.type ?? 'text');

          return (
            // Keyed by position only: changing the property must not remount the row and drop focus.
            <div key={i} className="flex items-center gap-1">
              <select
                aria-label={t.database.property}
                className={`${FIELD} w-24`}
                value={filter.propertyId}
                onChange={(e) =>
                  setFilter(i, {
                    propertyId: e.target.value,
                    op: opsFor(property(e.target.value)?.type ?? 'text')[0],
                    value: undefined,
                  })
                }
              >
                {db.properties.map((item) => (
                  <option key={item.id} value={item.id}>
                    {item.name}
                  </option>
                ))}
              </select>
              <select
                aria-label={t.database.condition}
                className={`${FIELD} w-28`}
                value={filter.op}
                onChange={(e) => setFilter(i, { op: e.target.value })}
              >
                {ops.map((op: FilterOp) => (
                  <option key={op} value={op}>
                    {t.database.ops[op]}
                  </option>
                ))}
              </select>
              {NO_VALUE.includes(filter.op) ? (
                <span className="flex-1" />
              ) : target?.type === 'select' || target?.type === 'multiSelect' || target?.type === 'tags' ? (
                <select
                  aria-label={t.database.value}
                  className={`${FIELD} flex-1`}
                  value={filter.value ?? ''}
                  onChange={(e) => setFilter(i, { value: e.target.value || undefined })}
                >
                  <option value="">{t.database.any}</option>
                  {(target.type === 'tags' ? tags : (target.options ?? [])).map((option) => (
                    <option key={option.id} value={option.id}>
                      {option.name}
                    </option>
                  ))}
                </select>
              ) : (
                <ValueField
                  type={target?.type === 'date' ? 'date' : 'text'}
                  label={t.database.value}
                  value={filter.value ?? ''}
                  onSave={(value) => setFilter(i, { value: value || undefined })}
                />
              )}
              <button
                type="button"
                aria-label={t.database.removeFilter}
                title={t.database.removeFilter}
                className="text-muted hover:bg-subtle flex size-6 shrink-0 cursor-pointer items-center justify-center rounded-md"
                onClick={() => onViewChange({ filters: view.filters.filter((_, index) => index !== i) })}
              >
                <Icon name="close" size={12} />
              </button>
            </div>
          );
        })}
        <button
          type="button"
          className={BUTTON}
          onClick={() =>
            onViewChange({
              filters: [
                ...view.filters,
                { propertyId: db.properties[0]?.id ?? 'title', op: opsFor(db.properties[0]?.type ?? 'text')[0] },
              ],
            })
          }
        >
          <Icon name="plus" size={12} />
          {t.database.addFilter}
        </button>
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
