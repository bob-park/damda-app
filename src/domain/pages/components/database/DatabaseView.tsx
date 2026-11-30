import { useEffect, useMemo, useState } from 'react';

import type { PageMeta } from '@/domain/pages/apis/pages.dto';
import PageTitle from '@/domain/pages/components/PageTitle';
import { useDatabaseUpdate, usePage, usePageCreate, usePages } from '@/domain/pages/queries/pages';
import { useTags } from '@/domain/tags/queries/tags';
import { useI18n } from '@/shared/providers/i18n/I18nProvider';
import { useStore } from '@/shared/store/rootStore';
import {
  type DatabaseDef,
  type PropertyType,
  type RowLike,
  addProperty,
  applyView,
  readDatabase,
  removeProperty,
  updateProperty,
  updateView,
} from '@/utils/database';

import TableView from './TableView';
import ViewToolbar from './ViewToolbar';

const newId = () => crypto.randomUUID();
const isRecord = (value: unknown): value is Record<string, unknown> =>
  typeof value === 'object' && value !== null && !Array.isArray(value);

interface DatabaseViewProps {
  pageId: string;
  /** Inside another page (the inline block): no title area, and it sizes to its content. */
  embedded?: boolean;
}

/** A database: its views over its rows (the page's children), full page or inline. */
export default function DatabaseView({ pageId, embedded = false }: DatabaseViewProps) {
  // state
  const [viewId, setViewId] = useState<string>();

  // store
  const closeTab = useStore((s) => s.closeTab);
  const showError = useStore((s) => s.showError);
  const openSearch = useStore((s) => s.openSearch);

  // hooks
  const { t, locale } = useI18n();

  // queries
  const { page, error } = usePage(pageId);
  const { pages } = usePages();
  const { tags } = useTags();
  const { updateDatabase } = useDatabaseUpdate();
  const { createPage } = usePageCreate();

  // useEffect
  useEffect(() => {
    if (error?.code === 'NOT_FOUND' && !embedded) {
      closeTab(pageId);
    } else if (error) {
      showError(error);
    }
  }, [error, pageId, embedded, closeTab, showError]);

  // memorize
  const db = useMemo(() => readDatabase(page?.database), [page?.database]);
  const view = db.views.find((item) => item.id === viewId) ?? db.views[0];
  const allRows = useMemo(() => pages.filter((item) => item.parentId === pageId), [pages, pageId]);
  const rows = useMemo(() => {
    if (!view) {
      return [];
    }

    // The list entries already carry everything a view reads.
    const shown = applyView(allRows as RowLike[], db, view, { tags, locale });

    return shown as PageMeta[];
  }, [allRows, db, view, tags, locale]);

  // handle
  /** Saves a new definition, keeping whatever else the stored one holds. */
  const save = (next: DatabaseDef) =>
    updateDatabase({ id: pageId, database: { ...(isRecord(page?.database) ? page.database : {}), ...next } });

  if (!page || !view) {
    return <div className="flex-1" />;
  }

  return (
    <div className={embedded ? 'flex w-full flex-col gap-2' : 'flex min-w-0 flex-1 flex-col overflow-hidden'}>
      {!embedded && (
        <div className="mx-auto w-full max-w-[1100px] shrink-0 px-2 pt-10 select-text">
          <PageTitle page={page} onEnter={() => undefined} onPickTag={openSearch} />
        </div>
      )}
      <div
        className={
          embedded
            ? 'flex flex-col gap-2'
            : 'mx-auto flex min-h-0 w-full max-w-[1100px] flex-1 flex-col gap-2 px-14 pb-6'
        }
      >
        <div className="flex shrink-0 items-center gap-2">
          <div
            role="tablist"
            aria-label={t.database.viewsLabel}
            className="flex min-w-0 flex-1 items-center gap-1 overflow-x-auto"
          >
            {db.views.map((item) => (
              <button
                key={item.id}
                type="button"
                role="tab"
                aria-selected={item.id === view.id}
                title={item.name}
                className={
                  item.id === view.id
                    ? 'bg-accent-subtle text-primary h-7 max-w-40 shrink-0 cursor-pointer truncate rounded-lg px-2.5 font-semibold'
                    : 'text-muted hover:bg-subtle h-7 max-w-40 shrink-0 cursor-pointer truncate rounded-lg px-2.5'
                }
                onClick={() => setViewId(item.id)}
              >
                {item.name}
              </button>
            ))}
          </div>
          <ViewToolbar
            db={db}
            view={view}
            onViewChange={(change) => save(updateView(db, view.id, change))}
            onAddProperty={(type: PropertyType) => save(addProperty(db, type, t.database.types[type], newId))}
            onNewRow={() => createPage(pageId)}
          />
        </div>
        <TableView
          rows={rows}
          properties={db.properties}
          view={view}
          onViewChange={(change) => save(updateView(db, view.id, change))}
          onPropertyChange={(id, change) => save(updateProperty(db, id, change))}
          onPropertyDelete={(id) => save(removeProperty(db, id))}
        />
      </div>
    </div>
  );
}
