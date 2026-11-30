import { useState } from 'react';

import type { PageMeta } from '@/domain/pages/apis/pages.dto';
import { usePagePropertiesPatch } from '@/domain/pages/queries/pages';
import type { Tag } from '@/domain/tags/apis/tags.dto';
import { useI18n } from '@/shared/providers/i18n/I18nProvider';
import { useStore } from '@/shared/store/rootStore';
import { type DatabaseDef, type RowLike, type ViewDef, cellText, groupRows } from '@/utils/database';
import { displayTitle } from '@/utils/pageTree';
import { tagStyle } from '@/utils/tagColors';

import cx from 'classnames';

interface BoardViewProps {
  rows: PageMeta[];
  db: DatabaseDef;
  view: ViewDef;
  tags: Tag[];
}

/**
 * One column per option of the view's `groupBy` select property, plus one for the rows without
 * an option. Dragging a card to another column sets that property; so does the card's own
 * "move to" control, for the keyboard.
 */
export default function BoardView({ rows, db, view, tags }: BoardViewProps) {
  // state
  const [dragId, setDragId] = useState<string>();
  const [overKey, setOverKey] = useState<string>();

  // store
  const openPage = useStore((s) => s.openPage);

  // hooks
  const { t } = useI18n();

  // queries
  const { patchProperties } = usePagePropertiesPatch();

  // handle
  const groupBy = db.properties.find((item) => item.id === view.groupBy && item.type === 'select');

  if (!groupBy) {
    return <p className="text-muted px-2 py-3">{t.database.chooseGroup}</p>;
  }

  const groups = groupRows(rows as RowLike[], db, view, t.database.none);
  const shown = view.visible.flatMap(
    (id) => db.properties.find((item) => item.id === id && item.type !== 'title' && item.id !== groupBy.id) ?? [],
  );

  // `null` takes the value out of the row: the card goes to the column without an option.
  // eslint-disable-next-line @rushstack/no-new-null
  const move = (rowId: string, key: string) => patchProperties({ id: rowId, patch: { [groupBy.id]: key || null } });

  return (
    <div className="flex min-h-0 flex-1 gap-3 overflow-auto pb-2">
      {groups.map((group) => (
        <section
          key={group.key}
          aria-label={group.label}
          className={cx('flex w-64 shrink-0 flex-col gap-2 rounded-xl p-2', {
            'bg-accent-subtle outline-primary outline-2': overKey === group.key && dragId !== undefined,
            'bg-base-200': !(overKey === group.key && dragId !== undefined),
          })}
          onDragOver={(e) => {
            e.preventDefault();
            setOverKey(group.key);
          }}
          onDrop={(e) => {
            e.preventDefault();

            if (dragId) {
              move(dragId, group.key);
            }

            setDragId(undefined);
            setOverKey(undefined);
          }}
        >
          <h3 className="flex shrink-0 items-center gap-2 px-1">
            <span
              className="rounded-md px-1.5 py-0.5 text-[12px]"
              style={group.color ? tagStyle(group.color) : undefined}
            >
              {group.label}
            </span>
            <span className="text-muted text-[12px]">{group.rows.length}</span>
          </h3>
          <ul className="flex min-h-8 flex-col gap-2">
            {group.rows.map((row) => {
              const title = displayTitle(row.title, t.pages.untitled);

              return (
                <li
                  key={row.id}
                  draggable
                  className="border-base-300 bg-card flex cursor-grab flex-col gap-1 rounded-lg border p-2"
                  onDragStart={(e) => {
                    e.dataTransfer.effectAllowed = 'move';
                    // A private type: the board may sit inside a page (the inline block), and
                    // the editor around it would insert plain text dropped on it.
                    e.dataTransfer.setData('application/x-damda-row', row.id);
                    setDragId(row.id);
                  }}
                  onDragEnd={() => {
                    setDragId(undefined);
                    setOverKey(undefined);
                  }}
                >
                  <button
                    type="button"
                    className="hover:text-primary cursor-pointer truncate text-left font-semibold"
                    title={title}
                    onClick={(e) => openPage(row.id, e.metaKey)}
                  >
                    {title}
                  </button>
                  {shown.map((property) => {
                    const text = cellText(row, property, tags);

                    return text ? (
                      <span
                        key={property.id}
                        className="text-muted truncate text-[12px]"
                        title={`${property.name}: ${text}`}
                      >
                        {text}
                      </span>
                    ) : undefined;
                  })}
                  <select
                    aria-label={t.database.cell(groupBy.name, title)}
                    className="border-base-300 bg-base-100 text-muted h-6 rounded-md border px-1 text-[12px]"
                    value={group.key}
                    onChange={(e) => move(row.id, e.target.value)}
                  >
                    {groups.map((target) => (
                      <option key={target.key} value={target.key}>
                        {target.label}
                      </option>
                    ))}
                  </select>
                </li>
              );
            })}
          </ul>
        </section>
      ))}
    </div>
  );
}
