import PageIcon from '@/domain/pages/components/PageIcon';
import { usePages } from '@/domain/pages/queries/pages';
import { useI18n } from '@/shared/providers/i18n/I18nProvider';
import { useStore } from '@/shared/store/rootStore';
import { displayTitle } from '@/utils/pageTree';

import { createReactBlockSpec } from '@blocknote/react';

/** A line that opens another page (usually a subpage created from here). */
export const createSubPage = createReactBlockSpec(
  { type: 'subPage', propSchema: { pageId: { default: '' } }, content: 'none' },
  {
    render: function SubPage({ block }) {
      // store
      const openPage = useStore((s) => s.openPage);

      // hooks
      const { t } = useI18n();

      // queries
      const { pages, isLoading } = usePages();

      // handle
      const page = pages.find((item) => item.id === block.props.pageId);

      // In the trash, deleted, or not synced yet: say so instead of opening nothing.
      if (!page) {
        return (
          <span contentEditable={false} className="text-muted py-0.5 line-through select-none">
            {isLoading ? '' : t.pages.linkMissing}
          </span>
        );
      }

      return (
        <button
          type="button"
          contentEditable={false}
          className="hover:bg-subtle flex w-full cursor-pointer items-center gap-2 rounded-lg px-1 py-0.5 text-left select-none"
          onClick={(e) => openPage(page.id, e.metaKey)}
        >
          <span className="flex w-5 shrink-0 justify-center" aria-hidden="true">
            <PageIcon page={page} size={16} />
          </span>
          <span
            className="truncate underline decoration-1 underline-offset-4"
            title={displayTitle(page.title, t.pages.untitled)}
          >
            {displayTitle(page.title, t.pages.untitled)}
          </span>
        </button>
      );
    },
  },
);
