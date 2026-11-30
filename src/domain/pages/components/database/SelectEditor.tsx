import { useRef, useState } from 'react';

import ConfirmDialog from '@/shared/components/dialog/ConfirmDialog';
import Icon from '@/shared/components/icon/Icon';
import useDismiss from '@/shared/hooks/useDismiss';
import { useI18n } from '@/shared/providers/i18n/I18nProvider';
import type { PropertyDef, SelectOption } from '@/utils/database';
import { TAG_COLORS, tagStyle } from '@/utils/tagColors';

const CHIP = 'inline-flex h-[22px] max-w-40 shrink-0 items-center rounded-md px-1.5 text-[12px]';

interface SelectEditorProps {
  property: PropertyDef;
  /** Chosen option ids: at most one for a select. */
  value: string[];
  multiple: boolean;
  /** Accessible name of the cell, e.g. "Status of Deploy guide". */
  label: string;
  onChange: (ids: string[]) => void;
  /** The option list of the property changed (created, recolored, deleted). */
  onOptionsChange: (options: SelectOption[]) => void;
}

/** A select or multi-select cell: shows the chosen options, and a popover to pick and manage them. */
export default function SelectEditor({
  property,
  value,
  multiple,
  label,
  onChange,
  onOptionsChange,
}: SelectEditorProps) {
  // ref
  const rootRef = useRef<HTMLDivElement>(null);
  const buttonRef = useRef<HTMLButtonElement>(null);

  // state
  const [open, setOpen] = useState(false);
  const [draft, setDraft] = useState('');
  const [deleting, setDeleting] = useState<SelectOption>();

  // hooks
  const { t } = useI18n();

  // The confirm dialog is inside the root; while it is up, nothing outside dismisses the popover.
  useDismiss([rootRef], open && !deleting, () => setOpen(false));

  // handle
  const options = property.options ?? [];
  const chosen = options.filter((option) => value.includes(option.id));
  const name = draft.trim();
  const canCreate = name !== '' && !options.some((option) => option.name.toLowerCase() === name.toLowerCase());

  const close = () => {
    setOpen(false);
    setDraft('');
    buttonRef.current?.focus();
  };

  const pick = (id: string) => {
    if (multiple) {
      onChange(value.includes(id) ? value.filter((item) => item !== id) : [...value, id]);
    } else {
      onChange(value.includes(id) ? [] : [id]);
      close();
    }
  };

  const create = () => {
    const option = { id: crypto.randomUUID(), name, color: TAG_COLORS[options.length % TAG_COLORS.length] };

    onOptionsChange([...options, option]);
    onChange(multiple ? [...value, option.id] : [option.id]);
    setDraft('');
  };

  return (
    <div
      ref={rootRef}
      className="relative min-w-0"
      onKeyDown={(e) => {
        if (e.key === 'Escape' && open) {
          e.stopPropagation();
          close();
        }
      }}
    >
      <button
        ref={buttonRef}
        type="button"
        aria-haspopup="dialog"
        aria-expanded={open}
        className="hover:bg-subtle flex min-h-7 w-full cursor-pointer flex-wrap items-center gap-1 rounded-md px-1 text-left"
        onClick={() => setOpen((v) => !v)}
      >
        {/* Read before the chips, so the name is "Status of X: Done", not the label alone. */}
        <span className="sr-only">{label}</span>
        {chosen.map((option) => (
          <span key={option.id} className={CHIP} style={tagStyle(option.color)} title={option.name}>
            <span className="truncate">{option.name}</span>
          </span>
        ))}
      </button>
      {open && (
        <div
          role="dialog"
          aria-label={property.name}
          className="border-base-300 bg-card motion-safe:animate-pop absolute top-8 left-0 z-20 flex w-60 origin-top-left flex-col gap-1 rounded-xl border p-2 shadow-lg"
        >
          <input
            autoFocus
            aria-label={t.database.optionName}
            placeholder={t.database.optionName}
            maxLength={40}
            value={draft}
            className="border-base-300 bg-base-100 h-8 rounded-lg border px-2 select-text"
            onChange={(e) => setDraft(e.target.value)}
            onKeyDown={(e) => {
              if (e.key === 'Enter' && !e.nativeEvent.isComposing && canCreate) {
                create();
              }
            }}
          />
          <ul className="flex max-h-56 flex-col overflow-y-auto overscroll-contain">
            {options
              .filter((option) => option.name.toLowerCase().includes(name.toLowerCase()))
              .map((option) => (
                <li key={option.id} className="hover:bg-subtle flex h-8 items-center gap-1 rounded-lg px-1">
                  <button
                    type="button"
                    aria-pressed={value.includes(option.id)}
                    className="flex min-w-0 flex-1 cursor-pointer items-center gap-2 text-left"
                    onClick={() => pick(option.id)}
                  >
                    <span className="w-3 shrink-0" aria-hidden="true">
                      {value.includes(option.id) ? '✓' : ''}
                    </span>
                    <span className={CHIP} style={tagStyle(option.color)} title={option.name}>
                      <span className="truncate">{option.name}</span>
                    </span>
                  </button>
                  <button
                    type="button"
                    aria-label={t.database.optionColor(option.name)}
                    title={t.database.optionColor(option.name)}
                    style={tagStyle(
                      TAG_COLORS[(TAG_COLORS.findIndex((c) => c === option.color) + 1) % TAG_COLORS.length],
                    )}
                    className="border-base-300 size-5 shrink-0 cursor-pointer rounded-full border"
                    onClick={() =>
                      onOptionsChange(
                        options.map((item) =>
                          item.id === option.id
                            ? {
                                ...item,
                                color:
                                  TAG_COLORS[(TAG_COLORS.findIndex((c) => c === item.color) + 1) % TAG_COLORS.length],
                              }
                            : item,
                        ),
                      )
                    }
                  />
                  <button
                    type="button"
                    aria-label={t.database.optionDelete(option.name)}
                    title={t.database.optionDelete(option.name)}
                    className="text-muted hover:bg-subtle flex size-6 shrink-0 cursor-pointer items-center justify-center rounded-md"
                    onClick={() => setDeleting(option)}
                  >
                    <Icon name="close" size={12} />
                  </button>
                </li>
              ))}
          </ul>
          {canCreate && (
            <button
              type="button"
              className="hover:bg-subtle cursor-pointer rounded-lg px-2 py-1.5 text-left"
              onClick={create}
            >
              {t.tags.create(name)}
            </button>
          )}
          {options.length === 0 && !canCreate && <p className="text-muted px-2 py-1">{t.database.noOptions}</p>}
        </div>
      )}
      <ConfirmDialog
        open={deleting !== undefined}
        title={t.database.confirmDeleteOption(deleting?.name ?? '')}
        body={t.database.confirmDeleteOptionBody}
        confirmLabel={t.database.deleteOption}
        onCancel={() => setDeleting(undefined)}
        onConfirm={() => {
          if (deleting) {
            onOptionsChange(options.filter((item) => item.id !== deleting.id));
          }

          setDeleting(undefined);
        }}
      />
    </div>
  );
}
