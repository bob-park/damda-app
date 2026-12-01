import { useEffect, useMemo, useState } from 'react';

import type { PageMeta } from '@/domain/pages/apis/pages.dto';
import PageTitle from '@/domain/pages/components/PageTitle';
import { useDatabaseUpdate, usePage, usePageCreate, usePages } from '@/domain/pages/queries/pages';
import { useI18n } from '@/shared/providers/i18n/I18nProvider';
import { useStore } from '@/shared/store/rootStore';
import {
  type DatabaseDef,
  type PropertyType,
  type RowLike,
  type TagLike,
  addProperty,
  addView,
  applyView,
  readDatabase,
  removeProperty,
  removeView,
  updateProperty,
  updateView,
} from '@/utils/database';

import BoardView from './BoardView';
import ListView from './ListView';
import TableView from './TableView';
import ViewTabs from './ViewTabs';
import ViewToolbar from './ViewToolbar';

const newId = () => crypto.randomUUID();
/** Which view of a database was last shown; per Mac, not part of the notes. */
const VIEW_KEY = 'damda.view.';

function recall(pageId: string): string | undefined {
  try {
    return localStorage.getItem(`${VIEW_KEY}${pageId}`) ?? undefined;
  } catch {
    return undefined;
  }
}
const isRecord = (value: unknown): value is Record<string, unknown> =>
  typeof value === 'object' && value !== null && !Array.isArray(value);

interface DatabaseViewProps {
  pageId: string;
  /** Inside another page (the inline block): no title area, and it sizes to its content. */
  embedded?: boolean;
}

/** A database: its views over its rows (the page's children), full page or inline. */
/** Pages have no tags of their own any more (see `tags::into_properties` in Rust): a column of
 * the old "tags" type, should one remain, shows nothing. */
const tags: TagLike[] = [];

export default function DatabaseView({ pageId, embedded = false }: DatabaseViewProps) {
  // state
  const [viewId, setViewId] = useState<string | undefined>(() => recall(pageId));

  // store
  const closeTab = useStore((s) => s.closeTab);
  const showError = useStore((s) => s.showError);

  // hooks
  const { t, locale } = useI18n();

  // queries
  const { page, error } = usePage(pageId);
  const { pages } = usePages();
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
  /** Shows a view and remembers it for this database on this Mac. */
  const selectView = (id: string | undefined) => {
    setViewId(id);

    try {
      if (id) {
        localStorage.setItem(`${VIEW_KEY}${pageId}`, id);
      }
    } catch {
      // Storage can be full or blocked; the first view shows next time.
    }
  };

  /** Saves a new definition, keeping whatever else the stored one holds. */
  const save = (next: DatabaseDef) =>
    updateDatabase({ id: pageId, database: { ...(isRecord(page?.database) ? page.database : {}), ...next } });

  if (!page || !view) {
    return <div className="flex-1" />;
  }

  return (
    <div className={embedded ? 'flex min-h-0 w-full flex-col gap-2' : 'flex min-w-0 flex-1 flex-col overflow-hidden'}>
      {!embedded && (
        <div className="mx-auto w-full max-w-[1100px] shrink-0 px-2 pt-10 select-text">
          <PageTitle page={page} onEnter={() => undefined} />
        </div>
      )}
      <div
        className={
          embedded
            ? 'flex flex-col gap-2'
            : 'mx-auto flex min-h-0 w-full max-w-[1100px] flex-1 flex-col gap-2 px-14 pb-6'
        }
      >
        <div className="flex shrink-0 flex-wrap items-center gap-2">
          <ViewTabs
            views={db.views}
            activeId={view.id}
            onSelect={selectView}
            onAdd={(type) => {
              const next = addView(db, type, t.database.views[type], newId);

              save(next);
              selectView(next.views.at(-1)?.id);
            }}
            onRename={(id, name) => save(updateView(db, id, { name }))}
            onDelete={(id) => save(removeView(db, id))}
          />
          <ViewToolbar
            db={db}
            view={view}
            rows={allRows as RowLike[]}
            onViewChange={(change) => save(updateView(db, view.id, change))}
            onAddProperty={(type: PropertyType) => save(addProperty(db, type, t.database.types[type], newId))}
            onNewRow={() => createPage(pageId)}
          />
        </div>
        {view.type === 'list' ? (
          <ListView rows={rows} db={db} view={view} tags={tags} />
        ) : view.type === 'board' ? (
          <BoardView rows={rows} db={db} view={view} tags={tags} />
        ) : (
          // A table, and any view type this version does not know.
          <TableView
            rows={rows}
            properties={db.properties}
            view={view}
            onViewChange={(change) => save(updateView(db, view.id, change))}
            onPropertyChange={(id, change) => save(updateProperty(db, id, change))}
            onPropertyDelete={(id) => save(removeProperty(db, id))}
          />
        )}
      </div>
    </div>
  );
}
