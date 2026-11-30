import type { PageMeta } from '@/domain/pages/apis/pages.dto';
import PageIcon from '@/domain/pages/components/PageIcon';
import type { Tag } from '@/domain/tags/apis/tags.dto';
import { useI18n } from '@/shared/providers/i18n/I18nProvider';
import { useStore } from '@/shared/store/rootStore';
import { type DatabaseDef, type RowLike, type ViewDef, cellText, groupRows } from '@/utils/database';
import { displayTitle } from '@/utils/pageTree';
import { tagStyle } from '@/utils/tagColors';

interface ListViewProps {
  rows: PageMeta[];
  db: DatabaseDef;
  view: ViewDef;
  tags: Tag[];
}

/** One line per row: its title and the visible properties as plain text. Clicking opens the row. */
export default function ListView({ rows, db, view, tags }: ListViewProps) {
  // store
  const openPage = useStore((s) => s.openPage);

  // hooks
  const { t } = useI18n();

  // handle
  const groups = groupRows(rows as RowLike[], db, view, t.database.none);
  const shown = view.visible.flatMap(
    (id) => db.properties.find((item) => item.id === id && item.type !== 'title') ?? [],
  );

  return (
    <div className="min-h-0 flex-1 overflow-y-auto">
      {groups.map((group) => (
        <section key={group.key} aria-label={group.label || view.name} className="mb-3">
          {group.label && (
            <h3 className="mb-1 flex items-center gap-2">
              <span
                className="rounded-md px-1.5 py-0.5 text-[12px]"
                style={group.color ? tagStyle(group.color) : undefined}
              >
                {group.label}
              </span>
              <span className="text-muted text-[12px]">{group.rows.length}</span>
            </h3>
          )}
          <ul>
            {group.rows.map((row) => {
              const title = displayTitle(row.title, t.pages.untitled);

              return (
                <li key={row.id}>
                  <button
                    type="button"
                    className="hover:bg-subtle flex h-8 w-full cursor-pointer items-center gap-2 rounded-lg px-1.5 text-left"
                    onClick={(e) => openPage(row.id, e.metaKey)}
                  >
                    <span className="flex w-4 shrink-0 justify-center" aria-hidden="true">
                      <PageIcon page={row as PageMeta} size={14} />
                    </span>
                    <span className="min-w-0 flex-1 truncate" title={title}>
                      {title}
                    </span>
                    {shown.map((property) => {
                      const text = cellText(row, property, tags);

                      return text ? (
                        <span
                          key={property.id}
                          className="text-muted max-w-48 shrink-0 truncate text-[12px]"
                          title={`${property.name}: ${text}`}
                        >
                          {text}
                        </span>
                      ) : undefined;
                    })}
                  </button>
                </li>
              );
            })}
          </ul>
        </section>
      ))}
      {rows.length === 0 && <p className="text-muted px-2 py-3">{t.database.empty}</p>}
    </div>
  );
}
