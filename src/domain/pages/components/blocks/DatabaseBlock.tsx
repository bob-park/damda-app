import PageIcon from '@/domain/pages/components/PageIcon';
import DatabaseView from '@/domain/pages/components/database/DatabaseView';
import { usePages } from '@/domain/pages/queries/pages';
import { useI18n } from '@/shared/providers/i18n/I18nProvider';
import { useStore } from '@/shared/store/rootStore';
import { displayTitle } from '@/utils/pageTree';

import { createReactBlockSpec } from '@blocknote/react';

/** A database shown inside a page. The database itself is a page (usually a child of this one). */
export const createDatabaseBlock = createReactBlockSpec(
  { type: 'database', propSchema: { pageId: { default: '' } }, content: 'none' },
  {
    render: function DatabaseBlock({ block }) {
      // store
      const openPage = useStore((s) => s.openPage);

      // hooks
      const { t } = useI18n();

      // queries
      const { pages, isLoading } = usePages();

      // handle
      const page = pages.find((item) => item.id === block.props.pageId && item.kind === 'database');

      if (!page) {
        return (
          <span contentEditable={false} className="text-muted py-0.5 line-through select-none">
            {isLoading ? '' : t.pages.linkMissing}
          </span>
        );
      }

      const stop = (e: { stopPropagation: () => void }) => e.stopPropagation();

      return (
        // What happens inside (typing in a cell, pasting, dragging a card) is the database's
        // business: none of it may reach the editor around it.
        <div
          contentEditable={false}
          className="border-base-300 flex w-full flex-col gap-2 rounded-xl border p-3 text-[13px] select-none"
          onKeyDown={stop}
          onKeyUp={stop}
          onBeforeInput={stop}
          onInput={stop}
          onPaste={stop}
          onCopy={stop}
          onCut={stop}
          onDragStart={stop}
          onDrop={stop}
          onMouseDown={stop}
        >
          <div className="flex items-center gap-2">
            <span className="flex w-5 shrink-0 justify-center" aria-hidden="true">
              <PageIcon page={page} size={16} />
            </span>
            <span className="min-w-0 flex-1 truncate font-semibold" title={displayTitle(page.title, t.pages.untitled)}>
              {displayTitle(page.title, t.pages.untitled)}
            </span>
            <button
              type="button"
              className="text-muted hover:bg-subtle cursor-pointer rounded-lg px-2 py-1 text-[12px]"
              onClick={(e) => openPage(page.id, e.metaKey)}
            >
              {t.database.openFull}
            </button>
          </div>
          <div className="flex max-h-[420px] min-h-64 flex-col">
            <DatabaseView pageId={page.id} embedded />
          </div>
        </div>
      );
    },
  },
);
