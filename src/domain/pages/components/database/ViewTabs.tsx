import { useRef, useState } from 'react';

import ConfirmDialog from '@/shared/components/dialog/ConfirmDialog';
import Icon from '@/shared/components/icon/Icon';
import useDismiss from '@/shared/hooks/useDismiss';
import { useI18n } from '@/shared/providers/i18n/I18nProvider';
import type { ViewDef } from '@/utils/database';

import cx from 'classnames';

const KINDS = ['table', 'list', 'board'] as const;
const ITEM =
  'hover:bg-subtle cursor-pointer rounded-lg px-2.5 py-1.5 text-left disabled:cursor-default disabled:opacity-40';

interface ViewTabsProps {
  views: ViewDef[];
  activeId: string;
  onSelect: (id: string) => void;
  onAdd: (type: (typeof KINDS)[number]) => void;
  onRename: (id: string, name: string) => void;
  onDelete: (id: string) => void;
}

/** The views of a database as tabs. The selected tab's menu renames or deletes it; `+` adds one. */
export default function ViewTabs({ views, activeId, onSelect, onAdd, onRename, onDelete }: ViewTabsProps) {
  // ref
  const rootRef = useRef<HTMLDivElement>(null);

  // state
  const [menu, setMenu] = useState<'add' | 'edit'>();
  const [name, setName] = useState('');
  const [deleting, setDeleting] = useState(false);

  // hooks
  const { t } = useI18n();

  useDismiss([rootRef], menu !== undefined && !deleting, () => setMenu(undefined));

  // handle
  const active = views.find((view) => view.id === activeId);

  const commitName = () => {
    if (active && name.trim() && name.trim() !== active.name) {
      onRename(active.id, name.trim());
    }
  };

  return (
    <div
      ref={rootRef}
      className="relative flex min-w-40 flex-1 items-center gap-1"
      onKeyDown={(e) => {
        if (e.key === 'Escape' && menu) {
          e.stopPropagation();
          setMenu(undefined);
        }
      }}
    >
      <div
        role="tablist"
        aria-label={t.database.viewsLabel}
        className="flex min-w-0 items-center gap-1 overflow-x-auto"
      >
        {views.map((view) => (
          <button
            key={view.id}
            type="button"
            role="tab"
            aria-selected={view.id === activeId}
            title={view.name}
            className={cx('h-7 max-w-40 shrink-0 cursor-pointer truncate rounded-lg px-2.5', {
              'bg-accent-subtle text-primary font-semibold': view.id === activeId,
              'text-muted hover:bg-subtle': view.id !== activeId,
            })}
            onClick={() => {
              setMenu(undefined);
              onSelect(view.id);
            }}
          >
            {view.name}
          </button>
        ))}
      </div>
      <button
        type="button"
        aria-label={t.database.viewOptions(active?.name ?? '')}
        aria-haspopup="dialog"
        aria-expanded={menu === 'edit'}
        title={t.database.viewOptions(active?.name ?? '')}
        className="text-muted hover:bg-subtle flex size-6 shrink-0 cursor-pointer items-center justify-center rounded-md"
        onClick={() => {
          setName(active?.name ?? '');
          setMenu(menu === 'edit' ? undefined : 'edit');
        }}
      >
        <Icon name="more" size={14} />
      </button>
      <button
        type="button"
        aria-label={t.database.addView}
        aria-haspopup="menu"
        aria-expanded={menu === 'add'}
        title={t.database.addView}
        className="text-muted hover:bg-subtle flex size-6 shrink-0 cursor-pointer items-center justify-center rounded-md"
        onClick={() => setMenu(menu === 'add' ? undefined : 'add')}
      >
        <Icon name="plus" size={14} />
      </button>
      {menu === 'add' && (
        <div
          role="menu"
          aria-label={t.database.addView}
          className="border-base-300 bg-card motion-safe:animate-pop absolute top-8 left-0 z-20 flex w-40 origin-top-left flex-col rounded-xl border p-1 shadow-lg"
        >
          {KINDS.map((kind, i) => (
            <button
              key={kind}
              type="button"
              role="menuitem"
              autoFocus={i === 0}
              className={ITEM}
              onClick={() => {
                setMenu(undefined);
                onAdd(kind);
              }}
            >
              {t.database.views[kind]}
            </button>
          ))}
        </div>
      )}
      {menu === 'edit' && active && (
        <div
          role="dialog"
          aria-label={active.name}
          className="border-base-300 bg-card motion-safe:animate-pop absolute top-8 left-0 z-20 flex w-52 origin-top-left flex-col gap-1 rounded-xl border p-2 shadow-lg"
        >
          <input
            autoFocus
            aria-label={t.database.renameView}
            maxLength={60}
            value={name}
            className="border-base-300 bg-base-100 h-8 rounded-lg border px-2 select-text"
            onChange={(e) => setName(e.target.value)}
            onBlur={commitName}
            onKeyDown={(e) => {
              if (e.key === 'Enter' && !e.nativeEvent.isComposing) {
                commitName();
                setMenu(undefined);
              }
            }}
          />
          <button
            type="button"
            disabled={views.length <= 1}
            className={cx(ITEM, 'text-error')}
            onClick={() => setDeleting(true)}
          >
            {t.database.deleteView}
          </button>
        </div>
      )}
      <ConfirmDialog
        open={deleting}
        title={t.database.confirmDeleteView(active?.name ?? '')}
        body={t.database.confirmDeleteViewBody}
        confirmLabel={t.database.deleteView}
        onCancel={() => setDeleting(false)}
        onConfirm={() => {
          setDeleting(false);
          setMenu(undefined);

          if (active) {
            onDelete(active.id);
          }
        }}
      />
    </div>
  );
}
