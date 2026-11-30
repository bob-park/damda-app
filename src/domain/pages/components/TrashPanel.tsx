import { useState } from 'react';

import type { PageMeta } from '@/domain/pages/apis/pages.dto';
import { usePagePurge, usePageRestore, useTrash, useTrashEmpty } from '@/domain/pages/queries/pages';
import ConfirmDialog from '@/shared/components/dialog/ConfirmDialog';
import Icon from '@/shared/components/icon/Icon';
import { useI18n } from '@/shared/providers/i18n/I18nProvider';
import { useStore } from '@/shared/store/rootStore';
import { displayTitle } from '@/utils/pageTree';

import PageIcon from './PageIcon';

const ACTION = 'text-muted hover:bg-subtle flex size-6 shrink-0 cursor-pointer items-center justify-center rounded-md';

/** Pages in the trash of the workspace on screen: bring one back, or delete it for good. */
export default function TrashPanel() {
  // state
  const [purging, setPurging] = useState<PageMeta>();
  const [emptying, setEmptying] = useState(false);

  // hooks
  const { t } = useI18n();

  // queries
  const { pages, isLoading } = useTrash();
  const { restorePage } = usePageRestore();
  const { purgePage } = usePagePurge();
  const { emptyTrash, isLoading: isEmptying } = useTrashEmpty();

  // store
  const workspaceId = useStore((s) => s.workspaceId);

  return (
    <div className="flex min-h-0 flex-1 flex-col gap-1 p-2">
      <div className="flex h-7 shrink-0 items-center justify-between gap-2 px-1.5">
        <h2 className="text-muted text-[11px] font-semibold">{t.trash.title}</h2>
        {pages.length > 0 && (
          <button
            type="button"
            disabled={isEmptying}
            className="text-error hover:bg-error/10 cursor-pointer rounded-md px-1.5 py-0.5 text-[12px] font-semibold disabled:cursor-default disabled:opacity-50"
            onClick={() => setEmptying(true)}
          >
            {t.trash.emptyAll}
          </button>
        )}
      </div>
      {pages.length === 0 && !isLoading ? (
        <p className="text-muted px-1.5 py-1">{t.trash.empty}</p>
      ) : (
        <ul className="flex min-h-0 flex-1 flex-col overflow-y-auto">
          {pages.map((page) => {
            const title = displayTitle(page.title, t.pages.untitled);

            return (
              <li key={page.id} className="hover:bg-subtle flex h-7 shrink-0 items-center gap-1 rounded-lg pr-1 pl-1.5">
                <span className="flex w-4 shrink-0 justify-center" aria-hidden="true">
                  <PageIcon page={page} size={14} />
                </span>
                <span className="min-w-0 flex-1 truncate" title={title}>
                  {title}
                </span>
                <button
                  type="button"
                  aria-label={t.trash.restoreOf(title)}
                  title={t.trash.restore}
                  className={ACTION}
                  onClick={() => restorePage(page.id)}
                >
                  <Icon name="restore" size={14} />
                </button>
                <button
                  type="button"
                  aria-label={t.trash.deleteOf(title)}
                  title={t.trash.deleteForever}
                  className={ACTION}
                  onClick={() => setPurging(page)}
                >
                  <Icon name="trash" size={14} />
                </button>
              </li>
            );
          })}
        </ul>
      )}
      <ConfirmDialog
        open={emptying}
        title={t.trash.confirmEmptyTitle}
        body={t.trash.confirmEmptyBody(pages.length)}
        confirmLabel={t.trash.emptyAll}
        onCancel={() => setEmptying(false)}
        onConfirm={() => {
          setEmptying(false);

          if (workspaceId) {
            emptyTrash(workspaceId);
          }
        }}
      />
      <ConfirmDialog
        open={purging !== undefined}
        title={t.trash.confirmTitle(displayTitle(purging?.title ?? '', t.pages.untitled))}
        body={t.trash.confirmBody}
        confirmLabel={t.trash.deleteForever}
        onCancel={() => setPurging(undefined)}
        onConfirm={() => {
          if (purging) {
            purgePage(purging.id);
          }

          setPurging(undefined);
        }}
      />
    </div>
  );
}
