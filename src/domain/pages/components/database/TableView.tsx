import { useRef, useState } from 'react';

import type { PageMeta } from '@/domain/pages/apis/pages.dto';
import ConfirmDialog from '@/shared/components/dialog/ConfirmDialog';
import Icon from '@/shared/components/icon/Icon';
import useDismiss from '@/shared/hooks/useDismiss';
import { useI18n } from '@/shared/providers/i18n/I18nProvider';
import type { PropertyDef, PropertyType, SelectOption, ViewDef } from '@/utils/database';

import Cell from './Cell';

const DEFAULT_WIDTH = 180;
const TITLE_WIDTH = 280;
const MIN_WIDTH = 80;
const TYPES: PropertyType[] = ['text', 'date', 'select', 'multiSelect', 'checkbox', 'url'];

interface HeaderProps {
  property: PropertyDef;
  width: number;
  onRename: (name: string) => void;
  onRetype: (type: PropertyType) => void;
  onHide: () => void;
  onDelete: () => void;
  onResize: (width: number) => void;
}

/** A column header: the name opens a menu to rename, retype, hide or delete; the right edge resizes. */
function Header({ property, width, onRename, onRetype, onHide, onDelete, onResize }: HeaderProps) {
  // ref
  const rootRef = useRef<HTMLDivElement>(null);
  const buttonRef = useRef<HTMLButtonElement>(null);

  // state
  const [open, setOpen] = useState(false);
  const [name, setName] = useState(property.name);
  const [dragWidth, setDragWidth] = useState<number>();
  const [confirming, setConfirming] = useState(false);

  // hooks
  const { t } = useI18n();

  useDismiss([rootRef], open && !confirming, () => setOpen(false));

  // handle
  const fixed = property.type === 'title' || property.type === 'tags';

  const commitName = () => {
    if (name.trim() && name.trim() !== property.name) {
      onRename(name.trim());
    }
  };

  const handleResizeStart = (e: React.PointerEvent) => {
    const startX = e.clientX;
    let latest = width;

    const move = (ev: PointerEvent) => {
      latest = Math.max(MIN_WIDTH, width + ev.clientX - startX);
      setDragWidth(latest);
    };
    const up = () => {
      window.removeEventListener('pointermove', move);
      window.removeEventListener('pointerup', up);
      setDragWidth(undefined);
      onResize(latest);
    };

    e.preventDefault();
    window.addEventListener('pointermove', move);
    window.addEventListener('pointerup', up);
  };

  return (
    <div
      ref={rootRef}
      role="columnheader"
      style={{ width: dragWidth ?? width }}
      className="border-base-300 text-muted relative flex h-8 shrink-0 items-center border-r border-b"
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
        title={property.name}
        className="hover:bg-subtle h-full min-w-0 flex-1 cursor-pointer truncate px-2 text-left"
        onClick={() => {
          setName(property.name);
          setOpen((v) => !v);
        }}
      >
        {property.name}
      </button>
      {/* Keyboard users set a width with the arrow keys; pointer users drag. */}
      <div
        role="separator"
        aria-orientation="vertical"
        aria-label={t.database.resize(property.name)}
        aria-valuenow={Math.round(dragWidth ?? width)}
        aria-valuemin={MIN_WIDTH}
        tabIndex={0}
        className="hover:bg-primary focus-visible:bg-primary absolute top-0 right-0 h-full w-2 cursor-col-resize"
        onPointerDown={handleResizeStart}
        onKeyDown={(e) => {
          const step = e.key === 'ArrowRight' ? 16 : e.key === 'ArrowLeft' ? -16 : 0;

          if (step) {
            e.preventDefault();
            onResize(Math.max(MIN_WIDTH, width + step));
          }
        }}
      />
      {open && (
        <div
          role="dialog"
          aria-label={property.name}
          className="border-base-300 bg-card text-base-content motion-safe:animate-pop absolute top-8 left-0 z-20 flex w-56 origin-top-left flex-col gap-1.5 rounded-xl border p-2 shadow-lg"
        >
          <input
            autoFocus
            aria-label={t.database.propertyName}
            maxLength={60}
            value={name}
            className="border-base-300 bg-base-100 h-8 rounded-lg border px-2 select-text"
            onChange={(e) => setName(e.target.value)}
            onBlur={commitName}
            onKeyDown={(e) => {
              if (e.key === 'Enter' && !e.nativeEvent.isComposing) {
                commitName();
                setOpen(false);
                buttonRef.current?.focus();
              }
            }}
          />
          {!fixed && (
            <label className="text-muted flex items-center gap-2 px-1 text-[12px]">
              {t.database.type}
              <select
                className="border-base-300 bg-base-100 text-base-content h-7 flex-1 rounded-md border px-1.5"
                value={property.type}
                onChange={(e) => onRetype(e.target.value as PropertyType)}
              >
                {TYPES.map((type) => (
                  <option key={type} value={type}>
                    {t.database.types[type]}
                  </option>
                ))}
                {!TYPES.some((type) => type === property.type) && (
                  <option value={property.type}>{property.type}</option>
                )}
              </select>
            </label>
          )}
          {property.type !== 'title' && (
            <button
              type="button"
              className="hover:bg-subtle cursor-pointer rounded-lg px-2 py-1.5 text-left"
              onClick={onHide}
            >
              {t.database.hide}
            </button>
          )}
          {!fixed && (
            <button
              type="button"
              className="text-error hover:bg-subtle cursor-pointer rounded-lg px-2 py-1.5 text-left"
              onClick={() => setConfirming(true)}
            >
              {t.database.deleteProperty}
            </button>
          )}
          <ConfirmDialog
            open={confirming}
            title={t.database.confirmDeleteProperty(property.name)}
            body={t.database.confirmDeletePropertyBody}
            confirmLabel={t.database.deleteProperty}
            onCancel={() => setConfirming(false)}
            onConfirm={() => {
              setConfirming(false);
              setOpen(false);
              onDelete();
            }}
          />
        </div>
      )}
    </div>
  );
}

interface TableViewProps {
  rows: PageMeta[];
  properties: PropertyDef[];
  view: ViewDef;
  onViewChange: (change: Partial<Omit<ViewDef, 'id'>>) => void;
  onPropertyChange: (id: string, change: Partial<Pick<PropertyDef, 'name' | 'type' | 'options'>>) => void;
  onPropertyDelete: (id: string) => void;
}

/** Rows as lines, properties as columns; every cell edits in place. */
export default function TableView({
  rows,
  properties,
  view,
  onViewChange,
  onPropertyChange,
  onPropertyDelete,
}: TableViewProps) {
  // hooks
  const { t } = useI18n();

  // handle
  const columns = view.visible.flatMap((id) => properties.find((property) => property.id === id) ?? []);
  const widthOf = (property: PropertyDef) =>
    view.widths?.[property.id] ?? (property.type === 'title' ? TITLE_WIDTH : DEFAULT_WIDTH);

  return (
    <div role="grid" aria-label={view.name} className="min-h-0 flex-1 overflow-auto">
      <div role="row" className="bg-base-100 sticky top-0 z-10 flex w-max min-w-full">
        {columns.map((property) => (
          <Header
            key={property.id}
            property={property}
            width={widthOf(property)}
            onRename={(name) => onPropertyChange(property.id, { name })}
            onRetype={(type) => onPropertyChange(property.id, { type })}
            onHide={() => onViewChange({ visible: view.visible.filter((id) => id !== property.id) })}
            onDelete={() => onPropertyDelete(property.id)}
            onResize={(width) => onViewChange({ widths: { ...view.widths, [property.id]: Math.round(width) } })}
          />
        ))}
        <div className="border-base-300 flex-1 border-b" />
      </div>
      {rows.map((row) => (
        <div key={row.id} role="row" className="hover:bg-subtle/50 flex w-max min-w-full">
          {columns.map((property) => (
            <div
              key={property.id}
              role="gridcell"
              style={{ width: widthOf(property) }}
              className="border-divider flex min-h-9 shrink-0 items-center border-r border-b px-1"
            >
              <div className="min-w-0 flex-1">
                <Cell
                  row={row}
                  property={property}
                  onOptionsChange={(options: SelectOption[]) => onPropertyChange(property.id, { options })}
                />
              </div>
            </div>
          ))}
          <div className="border-divider flex-1 border-b" />
        </div>
      ))}
      {rows.length === 0 && (
        <p className="text-muted flex items-center gap-1.5 px-2 py-3">
          <Icon name="database" size={14} />
          {t.database.empty}
        </p>
      )}
    </div>
  );
}
