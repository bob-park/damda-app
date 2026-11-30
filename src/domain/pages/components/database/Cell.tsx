import { useState } from 'react';

import type { PageMeta } from '@/domain/pages/apis/pages.dto';
import { usePagePropertiesPatch, usePageRename, usePageTrash } from '@/domain/pages/queries/pages';
import PageTags from '@/domain/tags/components/PageTags';
import ConfirmDialog from '@/shared/components/dialog/ConfirmDialog';
import Icon from '@/shared/components/icon/Icon';
import { useI18n } from '@/shared/providers/i18n/I18nProvider';
import { useStore } from '@/shared/store/rootStore';
import { type DateValue, type PropertyDef, type SelectOption, cellValue } from '@/utils/database';

import SelectEditor from './SelectEditor';

const INPUT = 'hover:bg-subtle focus:bg-base-100 h-7 w-full min-w-0 rounded-md bg-transparent px-1 select-text';

/** A text field that keeps its own draft and saves when the user leaves it or presses Enter. */
function TextField({
  value,
  label,
  type = 'text',
  onSave,
}: {
  value: string;
  label: string;
  type?: string;
  onSave: (v: string) => void;
}) {
  // state
  const [draft, setDraft] = useState<string>();

  return (
    <input
      type={type}
      aria-label={label}
      // Rust refuses a value over 16 KB; stop well before that, where the user can see it.
      maxLength={4000}
      value={draft ?? value}
      className={INPUT}
      onChange={(e) => setDraft(e.target.value)}
      onBlur={() => {
        if (draft !== undefined && draft !== value) {
          onSave(draft);
        }

        setDraft(undefined);
      }}
      onKeyDown={(e) => {
        if (e.key === 'Enter' && !e.nativeEvent.isComposing) {
          e.currentTarget.blur();
        } else if (e.key === 'Escape') {
          setDraft(undefined);
        }
      }}
    />
  );
}

interface CellProps {
  row: PageMeta;
  property: PropertyDef;
  /** The property's option list changed (a select cell created, recolored or deleted an option). */
  onOptionsChange: (options: SelectOption[]) => void;
}

/** One value of a row, shown and edited in place, by property type. Used by every view and by the row page. */
export default function Cell({ row, property, onOptionsChange }: CellProps) {
  // state
  const [confirmingTrash, setConfirmingTrash] = useState(false);

  // store
  const openPage = useStore((s) => s.openPage);
  const openSearch = useStore((s) => s.openSearch);

  // hooks
  const { t } = useI18n();

  // queries
  const { patchProperties } = usePagePropertiesPatch();
  const { renamePage } = usePageRename();
  // Rows are not in the sidebar tree, so this is where one is removed. It can be restored from the trash.
  const { trashPage } = usePageTrash();

  // handle
  const value = cellValue(row, property);
  const label = t.database.cell(property.name, row.title || t.pages.untitled);
  // `null` takes the key out of the row: an emptied cell stores nothing.
  // eslint-disable-next-line @rushstack/no-new-null
  const save = (next: unknown) => patchProperties({ id: row.id, patch: { [property.id]: next ?? null } });

  switch (property.type) {
    case 'title':
      return (
        <div className="group/cell flex min-w-0 items-center gap-1">
          <TextField
            value={row.title}
            label={label}
            onSave={(title) => {
              // A failure shows in the error banner (the mutation cache reports it).
              void renamePage({ id: row.id, title }).catch(() => undefined);
            }}
          />
          <button
            type="button"
            aria-label={t.database.openRow(row.title || t.pages.untitled)}
            title={t.database.open}
            className="text-muted hover:bg-subtle flex h-6 shrink-0 cursor-pointer items-center gap-1 rounded-md px-1.5 text-[11px] opacity-0 group-focus-within/cell:opacity-100 group-hover/cell:opacity-100"
            onClick={(e) => openPage(row.id, e.metaKey)}
          >
            <Icon name="page" size={12} />
            {t.database.open}
          </button>
          <button
            type="button"
            aria-label={t.database.trashRow(row.title || t.pages.untitled)}
            title={t.pages.moveToTrash}
            className="text-error hover:bg-error/10 flex size-6 shrink-0 cursor-pointer items-center justify-center rounded-md opacity-0 group-focus-within/cell:opacity-100 group-hover/cell:opacity-100"
            onClick={() => setConfirmingTrash(true)}
          >
            <Icon name="trash" size={12} />
          </button>
          <ConfirmDialog
            open={confirmingTrash}
            title={t.pages.confirmTrash(row.title || t.pages.untitled)}
            body={t.pages.confirmTrashBody(0)}
            confirmLabel={t.pages.moveToTrash}
            onCancel={() => setConfirmingTrash(false)}
            onConfirm={() => {
              setConfirmingTrash(false);
              trashPage(row.id);
            }}
          />
        </div>
      );
    case 'tags':
      return <PageTags pageId={row.id} tagIds={row.tags} onPick={openSearch} />;
    case 'checkbox':
      return (
        <input
          type="checkbox"
          aria-label={label}
          className="accent-primary mx-1 size-4 cursor-pointer"
          checked={value === true}
          onChange={(e) => save(e.target.checked)}
        />
      );
    case 'select':
    case 'multiSelect': {
      const multiple = property.type === 'multiSelect';
      const ids = Array.isArray(value) ? value : typeof value === 'string' ? [value] : [];

      return (
        <SelectEditor
          property={property}
          value={ids}
          multiple={multiple}
          label={label}
          onChange={(next) => save(multiple ? (next.length > 0 ? next : undefined) : next[0])}
          onOptionsChange={onOptionsChange}
        />
      );
    }
    case 'date': {
      const date = value as DateValue | undefined;
      const set = (start: string, end: string) =>
        save(start ? { start, ...(end && end >= start ? { end } : {}) } : undefined);

      return (
        <div className="flex min-w-0 items-center gap-1">
          <input
            type="date"
            aria-label={t.database.dateStart(label)}
            value={date?.start ?? ''}
            className={INPUT}
            onChange={(e) => set(e.target.value, date?.end ?? '')}
          />
          {date && (
            <input
              type="date"
              aria-label={t.database.dateEnd(label)}
              value={date.end ?? ''}
              min={date.start}
              className={INPUT}
              onChange={(e) => set(date.start, e.target.value)}
            />
          )}
        </div>
      );
    }
    default:
      // text, url, and any type this version does not know.
      return (
        <TextField
          value={typeof value === 'string' ? value : ''}
          label={label}
          type={property.type === 'url' ? 'url' : 'text'}
          onSave={(text) => save(text.trim() === '' ? undefined : text)}
        />
      );
  }
}
