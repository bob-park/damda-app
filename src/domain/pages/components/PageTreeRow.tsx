import { type DragEvent, type KeyboardEvent, type MouseEvent, useRef, useState } from 'react';

import Icon from '@/shared/components/icon/Icon';
import { stepMenuFocus } from '@/shared/components/menu/menuKeys';
import useDismiss from '@/shared/hooks/useDismiss';
import { useI18n } from '@/shared/providers/i18n/I18nProvider';
import type { DropZone, MoveAction, TreeNode } from '@/utils/pageTree';
import { displayTitle } from '@/utils/pageTree';

import cx from 'classnames';

import PageIcon from './PageIcon';

const MOVES = [
  ['up', 'moveUp'],
  ['down', 'moveDown'],
  ['indent', 'indent'],
  ['outdent', 'outdent'],
] as const;

const ACTION = 'text-muted hover:bg-subtle flex size-6 cursor-pointer items-center justify-center rounded-md';

interface PageTreeRowProps {
  node: TreeNode;
  expanded: boolean;
  active: boolean;
  /** The one row that is in the tab order (roving tabindex). */
  focusable: boolean;
  dropZone?: DropZone;
  canMove: (action: MoveAction) => boolean;
  onOpen: (newTab: boolean) => void;
  onToggle: () => void;
  onAddChild: () => void;
  onMove: (action: MoveAction) => void;
  onTrash: () => void;
  onCopyLink: () => void;
  onFocus: () => void;
  onKeyDown: (e: KeyboardEvent) => void;
  onDragStart: () => void;
  onDragOver: (zone: DropZone) => void;
  onDrop: () => void;
  onDragEnd: () => void;
}

/** One page in the sidebar tree: chevron, icon, title, and the hover actions. */
export default function PageTreeRow({
  node,
  expanded,
  active,
  focusable,
  dropZone,
  canMove,
  onOpen,
  onToggle,
  onAddChild,
  onMove,
  onTrash,
  onCopyLink,
  onFocus,
  onKeyDown,
  onDragStart,
  onDragOver,
  onDrop,
  onDragEnd,
}: PageTreeRowProps) {
  // ref
  const menuButtonRef = useRef<HTMLButtonElement>(null);
  const menuRef = useRef<HTMLDivElement>(null);

  // state
  const [menuOpen, setMenuOpen] = useState(false);

  // hooks
  const { t } = useI18n();

  // Its own button is "inside": pressing it toggles the menu rather than dismissing it first.
  useDismiss([menuRef, menuButtonRef], menuOpen, () => setMenuOpen(false));

  // handle
  const { page, children, depth } = node;
  const hasChildren = children.length > 0;

  const stop = (handler: () => void) => (e: MouseEvent) => {
    e.stopPropagation();
    handler();
  };

  const handleDragOver = (e: DragEvent) => {
    e.preventDefault();

    const rect = e.currentTarget.getBoundingClientRect();
    const ratio = (e.clientY - rect.top) / rect.height;

    onDragOver(ratio < 1 / 3 ? 'before' : ratio > 2 / 3 ? 'after' : 'inside');
  };

  /** Closes the menu and puts focus back on its button, so the keyboard keeps its place. */
  const closeMenu = () => {
    setMenuOpen(false);
    menuButtonRef.current?.focus();
  };

  const handleMenuKeyDown = (e: KeyboardEvent<HTMLElement>) => {
    // Keep the tree's arrow-key handling out of the open menu.
    e.stopPropagation();

    if (e.key === 'Escape') {
      closeMenu();

      return;
    }

    stepMenuFocus(e);
  };

  return (
    <div
      id={`tree-${page.id}`}
      role="treeitem"
      aria-label={displayTitle(page.title, t.pages.untitled)}
      aria-level={depth + 1}
      aria-expanded={hasChildren ? expanded : undefined}
      aria-selected={active}
      tabIndex={focusable ? 0 : -1}
      // While its menu is open the row must not start a drag: a press that moves a pixel on a
      // menu item would become a drag of the row instead of a click on the item.
      draggable={!menuOpen}
      style={{ paddingLeft: 4 + depth * 14 }}
      // The ring goes inside the edge: the row is as wide as the sidebar, and one drawn outside
      // it (the global 2px offset) would stick out past it.
      className={cx(
        'group motion-safe:animate-row relative flex h-7 shrink-0 cursor-pointer items-center gap-1 rounded-lg pr-1 focus-visible:-outline-offset-2',
        {
          'bg-accent-subtle text-primary font-semibold': active || dropZone === 'inside',
          'hover:bg-subtle': !active && dropZone !== 'inside',
          'shadow-[inset_0_2px_0_var(--color-primary)]': dropZone === 'before',
          'shadow-[inset_0_-2px_0_var(--color-primary)]': dropZone === 'after',
        },
      )}
      onClick={(e) => onOpen(e.metaKey)}
      onFocus={onFocus}
      onKeyDown={onKeyDown}
      onDragStart={(e) => {
        e.dataTransfer.effectAllowed = 'move';
        // A private type: dropped on the editor by accident, it carries no text to insert.
        e.dataTransfer.setData('application/x-damda-page', page.id);
        onDragStart();
      }}
      onDragOver={handleDragOver}
      onDrop={(e) => {
        e.preventDefault();
        onDrop();
      }}
      onDragEnd={onDragEnd}
    >
      {/* Mouse affordance only: the keyboard expands and collapses with the arrow keys. */}
      <button
        type="button"
        tabIndex={-1}
        aria-hidden="true"
        className={cx(
          ACTION,
          'shrink-0 motion-safe:transition-transform motion-safe:duration-200 motion-safe:ease-(--ease-out-quint)',
          {
            'rotate-90': expanded,
            invisible: !hasChildren,
          },
        )}
        onClick={stop(onToggle)}
      >
        <Icon name="chevron" size={12} />
      </button>
      <span className="flex w-4 shrink-0 justify-center" aria-hidden="true">
        <PageIcon page={page} size={14} />
      </span>
      <span className="min-w-0 flex-1 truncate" title={displayTitle(page.title, t.pages.untitled)}>
        {displayTitle(page.title, t.pages.untitled)}
      </span>
      <span
        className={cx('shrink-0 items-center gap-0.5', {
          flex: menuOpen,
          'hidden group-focus-within:flex group-hover:flex': !menuOpen,
        })}
      >
        <button
          type="button"
          tabIndex={focusable ? 0 : -1}
          aria-label={t.pages.rowMenu}
          ref={menuButtonRef}
          aria-haspopup="menu"
          aria-expanded={menuOpen}
          title={t.pages.rowMenu}
          className={ACTION}
          onClick={stop(() => setMenuOpen((open) => !open))}
          onKeyDown={(e) => {
            e.stopPropagation();

            // Reached when no move is possible and so no menu item could take focus.
            if (e.key === 'Escape') {
              setMenuOpen(false);
            }
          }}
        >
          <Icon name="more" size={14} />
        </button>
        <button
          type="button"
          tabIndex={focusable ? 0 : -1}
          aria-label={t.pages.newSubpage}
          title={t.pages.newSubpage}
          className={ACTION}
          onClick={stop(onAddChild)}
          onKeyDown={(e) => e.stopPropagation()}
        >
          <Icon name="plus" size={14} />
        </button>
      </span>
      {menuOpen && (
        <div
          ref={menuRef}
          role="menu"
          aria-label={t.pages.rowMenu}
          className="border-base-300 bg-card text-base-content motion-safe:animate-pop absolute top-7 right-1 z-10 flex min-w-32 origin-top-right flex-col rounded-xl border p-1 font-normal shadow-lg"
          onClick={(e) => e.stopPropagation()}
          onKeyDown={handleMenuKeyDown}
        >
          {MOVES.map(([action, label], i) => (
            <button
              key={action}
              type="button"
              role="menuitem"
              autoFocus={i === MOVES.findIndex(([a]) => canMove(a))}
              disabled={!canMove(action)}
              className="hover:bg-subtle cursor-pointer rounded-lg px-2.5 py-1.5 text-left disabled:cursor-default disabled:opacity-40"
              onClick={() => {
                closeMenu();
                onMove(action);
              }}
            >
              {t.pages[label]}
            </button>
          ))}
          <div className="border-divider my-1 border-t" role="separator" />
          <button
            type="button"
            role="menuitem"
            // The first thing to focus when no move is possible (a page on its own).
            autoFocus={!MOVES.some(([action]) => canMove(action))}
            className="hover:bg-subtle cursor-pointer rounded-lg px-2.5 py-1.5 text-left"
            onClick={() => {
              closeMenu();
              onCopyLink();
            }}
          >
            {t.pages.copyLink}
          </button>
          <button
            type="button"
            role="menuitem"
            className="text-error hover:bg-error/10 flex cursor-pointer items-center gap-1.5 rounded-lg px-2.5 py-1.5 text-left"
            onClick={() => {
              setMenuOpen(false);
              onTrash();
            }}
          >
            <Icon name="trash" size={14} />
            {t.pages.moveToTrash}
          </button>
        </div>
      )}
    </div>
  );
}
