import { type KeyboardEvent, useEffect, useRef, useState } from 'react';

import { usePages } from '@/domain/pages/queries/pages';
import {
  useWorkspaceCreate,
  useWorkspaceDelete,
  useWorkspaceRename,
  useWorkspaces,
} from '@/domain/workspaces/queries/workspaces';
import ConfirmDialog from '@/shared/components/dialog/ConfirmDialog';
import Icon from '@/shared/components/icon/Icon';
import { stepMenuFocus } from '@/shared/components/menu/menuKeys';
import useDismiss from '@/shared/hooks/useDismiss';
import { useI18n } from '@/shared/providers/i18n/I18nProvider';
import { useStore } from '@/shared/store/rootStore';

import cx from 'classnames';

const ITEM =
  'hover:bg-subtle flex cursor-pointer items-center gap-2 rounded-lg px-2.5 py-1.5 text-left disabled:cursor-default disabled:opacity-40';

/**
 * The current workspace at the top of the sidebar, with a menu to switch, add, rename and delete.
 * The row is level with the tab bar: the traffic lights overlap its left end, and its empty space
 * drags the window.
 */
export default function WorkspaceSwitcher() {
  // ref
  const rootRef = useRef<HTMLDivElement>(null);
  const buttonRef = useRef<HTMLButtonElement>(null);

  // state
  const [open, setOpen] = useState(false);
  const [draft, setDraft] = useState<{ mode: 'new' | 'rename'; name: string }>();
  const [deleting, setDeleting] = useState(false);

  // store
  const workspaceId = useStore((s) => s.workspaceId);
  const setWorkspace = useStore((s) => s.setWorkspace);
  const forgetWorkspace = useStore((s) => s.forgetWorkspace);

  // hooks
  const { t } = useI18n();

  // queries
  const { workspaces } = useWorkspaces();
  const { pages } = usePages();
  const { createWorkspace } = useWorkspaceCreate({ onSuccess: (ws) => setWorkspace(ws.id) });
  const { renameWorkspace } = useWorkspaceRename();
  const { deleteWorkspace } = useWorkspaceDelete({
    onSuccess: (id) => {
      forgetWorkspace(id);

      const next = workspaces.find((ws) => ws.id !== id);

      if (next) {
        setWorkspace(next.id);
      }
    },
  });

  useDismiss([rootRef], open, () => {
    setOpen(false);
    setDraft(undefined);
  });

  // useEffect
  useEffect(() => {
    // ⌘1…⌘9 show the n-th workspace. `code`, so it works with any input source.
    const handleKeyDown = (e: globalThis.KeyboardEvent) => {
      const digit = /^Digit([1-9])$/.exec(e.code)?.[1];
      const target = digit ? workspaces[Number(digit) - 1] : undefined;

      // Not while the search dialog is open: its results belong to the workspace on screen.
      if (e.metaKey && !e.shiftKey && !e.altKey && target && !useStore.getState().search) {
        e.preventDefault();
        setWorkspace(target.id);
      }
    };

    window.addEventListener('keydown', handleKeyDown);

    return () => window.removeEventListener('keydown', handleKeyDown);
  }, [workspaces, setWorkspace]);

  // handle
  const current = workspaces.find((ws) => ws.id === workspaceId);
  // The server has the last word (pages in the trash count too); this only avoids an obvious error.
  const canDelete = workspaces.length > 1 && pages.length === 0;

  const close = () => {
    setOpen(false);
    setDraft(undefined);
    buttonRef.current?.focus();
  };

  const commitDraft = () => {
    const name = draft?.name.trim();

    if (draft && name) {
      if (draft.mode === 'new') {
        createWorkspace(name);
      } else if (current) {
        renameWorkspace({ id: current.id, name });
      }
    }

    close();
  };

  const handleMenuKeyDown = (e: KeyboardEvent<HTMLElement>) => {
    if (e.key === 'Escape') {
      e.preventDefault();
      close();
    } else if (!draft) {
      stepMenuFocus(e);
    }
  };

  return (
    <div ref={rootRef} className="relative flex h-9 shrink-0 items-center pr-2 pl-9" data-tauri-drag-region>
      <button
        ref={buttonRef}
        type="button"
        aria-haspopup="menu"
        aria-expanded={open}
        aria-label={t.workspaces.switcher(current?.name ?? '')}
        title={current?.name}
        className="hover:bg-subtle flex h-7 min-w-0 cursor-pointer items-center gap-1 rounded-lg px-2 font-semibold"
        onClick={() => setOpen((value) => !value)}
      >
        <span className="truncate">{current?.name}</span>
        <span className="text-muted shrink-0 rotate-90">
          <Icon name="chevron" size={12} />
        </span>
      </button>
      {open && (
        <div
          role="menu"
          aria-label={t.workspaces.menu}
          className="border-base-300 bg-card motion-safe:animate-pop absolute top-9 right-2 left-2 z-20 flex origin-top-right flex-col rounded-xl border p-1 shadow-lg"
          onKeyDown={handleMenuKeyDown}
        >
          {workspaces.map((ws, i) => (
            <button
              key={ws.id}
              type="button"
              role="menuitemradio"
              aria-checked={ws.id === workspaceId}
              autoFocus={ws.id === workspaceId}
              className={cx(ITEM, { 'text-primary font-semibold': ws.id === workspaceId })}
              onClick={() => {
                setWorkspace(ws.id);
                close();
              }}
            >
              <span className="min-w-0 flex-1 truncate" title={ws.name}>
                {ws.name}
              </span>
              {i < 9 && <kbd className="text-muted text-[11px] font-normal">⌘{i + 1}</kbd>}
            </button>
          ))}
          <div className="border-divider my-1 border-t" role="separator" />
          {draft ? (
            <input
              autoFocus
              aria-label={draft.mode === 'new' ? t.workspaces.new : t.workspaces.rename}
              placeholder={t.workspaces.namePlaceholder}
              maxLength={80}
              value={draft.name}
              className="border-base-300 bg-base-100 m-1 h-8 rounded-lg border px-2 select-text"
              onChange={(e) => setDraft({ mode: draft.mode, name: e.target.value })}
              onKeyDown={(e) => {
                // Enter while composing Korean only confirms the syllable.
                if (e.key === 'Enter' && !e.nativeEvent.isComposing) {
                  // Focus returns to the switcher button; without this the same Enter reopens the menu.
                  e.preventDefault();
                  commitDraft();
                }
              }}
            />
          ) : (
            <>
              <button
                type="button"
                role="menuitem"
                className={ITEM}
                onClick={() => setDraft({ mode: 'new', name: '' })}
              >
                {t.workspaces.new}
              </button>
              <button
                type="button"
                role="menuitem"
                disabled={!current}
                className={ITEM}
                onClick={() => setDraft({ mode: 'rename', name: current?.name ?? '' })}
              >
                {t.workspaces.rename}
              </button>
              <button
                type="button"
                role="menuitem"
                disabled={!canDelete || !current}
                className={cx(ITEM, 'text-error')}
                onClick={() => {
                  setOpen(false);
                  setDeleting(true);
                }}
              >
                {t.workspaces.delete}
              </button>
              {!canDelete && <p className="text-muted px-2.5 pt-0.5 pb-1 text-[12px]">{t.workspaces.deleteHint}</p>}
            </>
          )}
        </div>
      )}
      <ConfirmDialog
        open={deleting}
        title={t.workspaces.confirmTitle(current?.name ?? '')}
        body={t.workspaces.confirmBody}
        confirmLabel={t.workspaces.delete}
        onCancel={() => {
          setDeleting(false);
          buttonRef.current?.focus();
        }}
        onConfirm={() => {
          if (current) {
            deleteWorkspace(current.id);
          }

          setDeleting(false);
          buttonRef.current?.focus();
        }}
      />
    </div>
  );
}
