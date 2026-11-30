import { useRef, useState } from 'react';

import type { Tag } from '@/domain/tags/apis/tags.dto';
import { usePageTagsUpdate, useTagCreate, useTagDelete, useTagUpdate, useTags } from '@/domain/tags/queries/tags';
import ConfirmDialog from '@/shared/components/dialog/ConfirmDialog';
import Icon from '@/shared/components/icon/Icon';
import useDismiss from '@/shared/hooks/useDismiss';
import { useI18n } from '@/shared/providers/i18n/I18nProvider';
import { TAG_COLORS, tagStyle } from '@/utils/tagColors';

import cx from 'classnames';

import TagChip from './TagChip';

interface PageTagsProps {
  pageId: string;
  /** Tag ids on the page, in order. Ids the tag list does not know are not shown, and are kept. */
  tagIds: string[];
  /** A chip was clicked: show the pages with that tag. */
  onPick: (tagId: string) => void;
}

/** The page's tags under its title, with a picker to add, remove, create and manage them. */
export default function PageTags({ pageId, tagIds, onPick }: PageTagsProps) {
  // ref
  const rootRef = useRef<HTMLDivElement>(null);
  const buttonRef = useRef<HTMLButtonElement>(null);

  // state
  const [open, setOpen] = useState(false);
  const [filter, setFilter] = useState('');
  const [editing, setEditing] = useState<{ id: string; name: string }>();
  const [deleting, setDeleting] = useState<Tag>();

  // hooks
  const { t } = useI18n();

  // queries
  const { tags } = useTags();
  const { updatePageTags } = usePageTagsUpdate();
  const { createTag } = useTagCreate({
    onSuccess: (tag) => {
      // Unknown ids stay where they were; the new tag goes last.
      if (!tagIds.includes(tag.id)) {
        updatePageTags({ pageId, tagIds: [...tagIds, tag.id] });
      }

      setFilter('');
    },
  });
  const { updateTag } = useTagUpdate();
  const { deleteTag } = useTagDelete();

  // handle
  const onPage = tagIds.flatMap((id) => tags.find((tag) => tag.id === id) ?? []);
  const query = filter.trim().toLowerCase();
  const matches = tags.filter((tag) => tag.name.toLowerCase().includes(query));
  const canCreate = query !== '' && !tags.some((tag) => tag.name.toLowerCase() === query);

  const toggle = (id: string) => {
    updatePageTags({ pageId, tagIds: tagIds.includes(id) ? tagIds.filter((item) => item !== id) : [...tagIds, id] });
  };

  /** Closes the picker. `refocus` puts focus back on its button (Escape, toggle, after a delete). */
  const close = (refocus = true) => {
    setOpen(false);
    setFilter('');
    setEditing(undefined);

    if (refocus) {
      buttonRef.current?.focus();
    }
  };

  // The confirm dialog is rendered inside the root, so using it is not leaving the picker.
  // Focus went somewhere else on purpose: it is not pulled back.
  useDismiss([rootRef], open, () => close(false));

  const commitRename = () => {
    const name = editing?.name.trim();

    if (editing && name) {
      updateTag({ id: editing.id, name });
    }

    setEditing(undefined);
  };

  return (
    <div
      ref={rootRef}
      className="relative flex flex-wrap items-center gap-1"
      onKeyDown={(e) => {
        if (e.key === 'Escape' && open) {
          e.stopPropagation();
          close();
        }
      }}
    >
      {onPage.map((tag) => (
        <TagChip key={tag.id} tag={tag} label={t.tags.showPages(tag.name)} onClick={() => onPick(tag.id)} />
      ))}
      <button
        ref={buttonRef}
        type="button"
        aria-haspopup="dialog"
        aria-expanded={open}
        className="text-muted hover:bg-subtle flex h-[22px] cursor-pointer items-center gap-1 rounded-md px-1.5 text-[12px]"
        onClick={() => (open ? close() : setOpen(true))}
      >
        <Icon name="plus" size={12} />
        {t.tags.add}
      </button>
      {open && (
        <div
          role="dialog"
          aria-label={t.tags.picker}
          className="border-base-300 bg-card motion-safe:animate-pop absolute top-7 left-0 z-20 flex w-64 origin-top-left flex-col gap-1 rounded-xl border p-2 text-[13px] shadow-lg"
        >
          <input
            autoFocus
            aria-label={t.tags.filter}
            placeholder={t.tags.filter}
            maxLength={40}
            value={filter}
            className="border-base-300 bg-base-100 h-8 rounded-lg border px-2"
            onChange={(e) => setFilter(e.target.value)}
            onKeyDown={(e) => {
              if (e.key === 'Enter' && !e.nativeEvent.isComposing && canCreate) {
                createTag(filter);
              }
            }}
          />
          <ul className="flex max-h-56 flex-col overflow-y-auto overscroll-contain">
            {matches.map((tag) => (
              <li key={tag.id} className="flex flex-col">
                <div className="hover:bg-subtle flex h-8 items-center gap-1 rounded-lg px-1">
                  {editing?.id === tag.id ? (
                    <input
                      autoFocus
                      aria-label={t.tags.rename}
                      maxLength={40}
                      value={editing.name}
                      className="border-base-300 bg-base-100 h-6 min-w-0 flex-1 rounded-md border px-1.5"
                      onChange={(e) => setEditing({ id: tag.id, name: e.target.value })}
                      onKeyDown={(e) => {
                        if (e.key === 'Enter' && !e.nativeEvent.isComposing) {
                          commitRename();
                        }
                      }}
                    />
                  ) : (
                    <label className="flex min-w-0 flex-1 cursor-pointer items-center gap-2">
                      <input
                        type="checkbox"
                        className="accent-primary"
                        checked={tagIds.includes(tag.id)}
                        onChange={() => toggle(tag.id)}
                      />
                      <TagChip tag={tag} />
                    </label>
                  )}
                  <button
                    type="button"
                    aria-label={t.tags.edit(tag.name)}
                    aria-expanded={editing?.id === tag.id}
                    title={t.tags.edit(tag.name)}
                    className="text-muted hover:bg-subtle flex size-6 shrink-0 cursor-pointer items-center justify-center rounded-md"
                    onClick={() =>
                      editing?.id === tag.id ? commitRename() : setEditing({ id: tag.id, name: tag.name })
                    }
                  >
                    <Icon name="more" size={14} />
                  </button>
                </div>
                {editing?.id === tag.id && (
                  <div className="flex items-center gap-1 px-1 pt-0.5 pb-1.5">
                    <div role="radiogroup" aria-label={t.tags.color} className="flex flex-1 gap-1">
                      {TAG_COLORS.map((color) => (
                        <button
                          key={color}
                          type="button"
                          role="radio"
                          aria-checked={tag.color === color}
                          aria-label={t.tags.colors[color]}
                          title={t.tags.colors[color]}
                          style={tagStyle(color)}
                          className={cx('size-5 cursor-pointer rounded-full text-[10px] font-bold', {
                            'outline-primary outline-2 outline-offset-1': tag.color === color,
                          })}
                          onClick={() => updateTag({ id: tag.id, color })}
                        >
                          {tag.color === color ? '✓' : ''}
                        </button>
                      ))}
                    </div>
                    <button
                      type="button"
                      aria-label={t.tags.deleteOf(tag.name)}
                      title={t.tags.delete}
                      className="text-error hover:bg-subtle flex size-6 shrink-0 cursor-pointer items-center justify-center rounded-md"
                      onClick={() => setDeleting(tag)}
                    >
                      <Icon name="trash" size={14} />
                    </button>
                  </div>
                )}
              </li>
            ))}
          </ul>
          {canCreate && (
            <button
              type="button"
              className="hover:bg-subtle cursor-pointer rounded-lg px-2 py-1.5 text-left"
              onClick={() => createTag(filter)}
            >
              {t.tags.create(filter.trim())}
            </button>
          )}
          {matches.length === 0 && !canCreate && <p className="text-muted px-2 py-1">{t.tags.empty}</p>}
        </div>
      )}
      <ConfirmDialog
        open={deleting !== undefined}
        title={t.tags.confirmTitle(deleting?.name ?? '')}
        body={t.tags.confirmBody}
        confirmLabel={t.tags.delete}
        onCancel={() => setDeleting(undefined)}
        onConfirm={() => {
          if (deleting) {
            deleteTag(deleting.id);
          }

          setDeleting(undefined);
          // The dialog took focus; closing the picker hands it back to the button.
          close();
        }}
      />
    </div>
  );
}
