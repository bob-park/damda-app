import { type KeyboardEvent, useMemo, useState } from 'react';

import { useDatabaseCreate, usePageCreate, usePageMove, usePageTrash, usePages } from '@/domain/pages/queries/pages';
import ConfirmDialog from '@/shared/components/dialog/ConfirmDialog';
import Icon from '@/shared/components/icon/Icon';
import { useI18n } from '@/shared/providers/i18n/I18nProvider';
import { useStore } from '@/shared/store/rootStore';
import { defaultDatabase } from '@/utils/database';
import { pageLink } from '@/utils/pageLink';
import {
  type DropZone,
  type MoveAction,
  ancestorIds,
  buildTree,
  displayTitle,
  dropTarget,
  moveTarget,
  visibleRows,
} from '@/utils/pageTree';

import NewItemMenu from './NewItemMenu';
import PageTreeRow from './PageTreeRow';

const focusRow = (id: string) => document.getElementById(`tree-${id}`)?.focus();

/** The sidebar's page tree: open, create, expand, and move pages by drag or from the row menu. */
export default function PageTree() {
  // state
  const [focusedId, setFocusedId] = useState<string>();
  const [dragId, setDragId] = useState<string>();
  const [drop, setDrop] = useState<{ id: string; zone: DropZone }>();
  // The page the user asked to move to the trash, until they confirm.
  const [trashing, setTrashing] = useState<string>();

  // store
  const activeTabId = useStore((s) => s.activeTabId);
  const expandedIds = useStore((s) => s.expandedIds);
  const openPage = useStore((s) => s.openPage);
  const toggleExpanded = useStore((s) => s.toggleExpanded);
  const expand = useStore((s) => s.expand);
  const openSearch = useStore((s) => s.openSearch);

  // hooks
  const { t } = useI18n();

  // queries
  const { pages, isLoading } = usePages();
  const { createPage } = usePageCreate({
    onSuccess: (page) => {
      if (page.parentId) {
        expand([page.parentId]);
      }

      openPage(page.id);
    },
  });
  const { movePage } = usePageMove();
  // The tabs of the trashed pages close when the refetched list no longer has them (App prunes).
  const { trashPage } = usePageTrash();
  const { createDatabase } = useDatabaseCreate({ onSuccess: (page) => openPage(page.id) });

  // memorize
  const rows = useMemo(() => visibleRows(buildTree(pages), new Set(expandedIds)), [pages, expandedIds]);

  // handle
  const tabStopId = rows.some((row) => row.page.id === focusedId) ? focusedId : (activeTabId ?? rows[0]?.page.id);

  const handleMove = (id: string, action: MoveAction) => {
    const target = moveTarget(pages, id, action);

    if (!target) {
      return;
    }

    if (action === 'indent' && target.parentId) {
      expand([target.parentId]);
    }

    movePage({ id, ...target });
  };

  const handleDrop = () => {
    const target = dragId && drop && dropTarget(pages, dragId, drop.id, drop.zone);

    if (dragId && drop && target) {
      if (drop.zone === 'inside') {
        expand([drop.id]);
      }

      movePage({ id: dragId, ...target });
    }

    setDragId(undefined);
    setDrop(undefined);
  };

  const handleKeyDown = (e: KeyboardEvent, index: number) => {
    const { page, children } = rows[index];
    const isExpanded = expandedIds.includes(page.id);

    const focusAt = (i: number) => {
      const row = rows[i];

      if (row) {
        setFocusedId(row.page.id);
        focusRow(row.page.id);
      }
    };

    switch (e.key) {
      case 'ArrowDown':
        focusAt(index + 1);
        break;
      case 'ArrowUp':
        focusAt(index - 1);
        break;
      case 'ArrowRight':
        if (children.length > 0 && !isExpanded) {
          toggleExpanded(page.id);
        } else if (children.length > 0) {
          focusAt(index + 1);
        }
        break;
      case 'ArrowLeft':
        if (children.length > 0 && isExpanded) {
          toggleExpanded(page.id);
        } else {
          focusAt(rows.findIndex((row) => row.page.id === page.parentId));
        }
        break;
      case 'Enter':
        openPage(page.id, e.metaKey);
        break;
      default:
        return;
    }

    e.preventDefault();
  };

  return (
    <div className="flex min-h-0 flex-1 flex-col gap-1 p-2">
      <button
        type="button"
        aria-keyshortcuts="Meta+K"
        className="border-base-300 bg-base-100 text-muted flex h-7 shrink-0 cursor-pointer items-center gap-1.5 rounded-lg border px-1.5 focus-visible:-outline-offset-2"
        onClick={() => openSearch()}
      >
        <Icon name="search" size={14} />
        <span className="flex-1 text-left">{t.nav.search}</span>
        <kbd className="text-[11px]">⌘K</kbd>
      </button>
      <NewItemMenu
        onNewPage={() => createPage(undefined)}
        onNewDatabase={() =>
          createDatabase({
            database: defaultDatabase(
              { title: t.database.titleProperty, tags: t.database.tagsProperty, view: t.database.views.table },
              () => crypto.randomUUID(),
            ),
          })
        }
      />
      {/* What follows is the list itself, set apart from the buttons above. */}
      <div className="border-divider mx-0.5 mt-1 border-t" role="presentation" />
      <p className="text-muted px-1.5 pt-1 text-[11px] font-semibold" aria-hidden="true">
        {t.nav.pages}
      </p>
      {rows.length === 0 && !isLoading ? (
        <p className="text-muted px-1.5 py-1">{t.pages.empty}</p>
      ) : (
        <div role="tree" aria-label={t.nav.pages} className="flex min-h-0 flex-1 flex-col overflow-y-auto">
          {rows.map((node, index) => (
            <PageTreeRow
              key={node.page.id}
              node={node}
              expanded={expandedIds.includes(node.page.id)}
              active={node.page.id === activeTabId}
              focusable={node.page.id === tabStopId}
              dropZone={drop?.id === node.page.id && dragId !== node.page.id ? drop.zone : undefined}
              canMove={(action) => moveTarget(pages, node.page.id, action) !== undefined}
              onOpen={(newTab) => openPage(node.page.id, newTab)}
              onToggle={() => toggleExpanded(node.page.id)}
              onAddChild={() => createPage(node.page.id)}
              onMove={(action) => handleMove(node.page.id, action)}
              onTrash={() => setTrashing(node.page.id)}
              onCopyLink={() => {
                void navigator.clipboard.writeText(pageLink(node.page.id));
              }}
              onFocus={() => setFocusedId(node.page.id)}
              onKeyDown={(e) => handleKeyDown(e, index)}
              onDragStart={() => setDragId(node.page.id)}
              onDragOver={(zone) => setDrop({ id: node.page.id, zone })}
              onDrop={handleDrop}
              onDragEnd={() => {
                setDragId(undefined);
                setDrop(undefined);
              }}
            />
          ))}
        </div>
      )}
      <ConfirmDialog
        open={trashing !== undefined}
        title={t.pages.confirmTrash(displayTitle(pages.find((p) => p.id === trashing)?.title ?? '', t.pages.untitled))}
        body={t.pages.confirmTrashBody(
          trashing ? pages.filter((p) => ancestorIds(pages, p.id).includes(trashing)).length : 0,
        )}
        confirmLabel={t.pages.moveToTrash}
        onCancel={() => setTrashing(undefined)}
        onConfirm={() => {
          if (trashing) {
            trashPage(trashing);
          }

          setTrashing(undefined);
        }}
      />
    </div>
  );
}
