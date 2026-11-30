import { useMemo } from 'react';

import type { PageMeta } from '@/domain/pages/apis/pages.dto';
import { useDatabaseUpdate, usePage } from '@/domain/pages/queries/pages';
import { readDatabase, updateProperty } from '@/utils/database';

import Cell from './Cell';

const isRecord = (value: unknown): value is Record<string, unknown> =>
  typeof value === 'object' && value !== null && !Array.isArray(value);

/**
 * The properties of a row, under its title on its own page: every property of the database it
 * belongs to except the title and the tags, which the page already shows.
 */
export default function RowProperties({ row, databaseId }: { row: PageMeta; databaseId: string }) {
  // queries
  const { page: database } = usePage(databaseId);
  const { updateDatabase } = useDatabaseUpdate();

  // memorize
  const db = useMemo(() => readDatabase(database?.database), [database?.database]);

  // handle
  const properties = db.properties.filter((property) => property.type !== 'title' && property.type !== 'tags');

  if (properties.length === 0) {
    return null;
  }

  return (
    <dl className="grid w-full grid-cols-[140px_minmax(0,1fr)] items-center gap-x-3 gap-y-0.5 px-[54px] pb-3 text-[13px]">
      {properties.map((property) => (
        <div key={property.id} className="contents">
          <dt className="text-muted truncate" title={property.name}>
            {property.name}
          </dt>
          <dd className="min-w-0">
            <Cell
              row={row}
              property={property}
              onOptionsChange={(options) =>
                updateDatabase({
                  id: databaseId,
                  database: {
                    ...(isRecord(database?.database) ? database.database : {}),
                    ...updateProperty(db, property.id, { options }),
                  },
                })
              }
            />
          </dd>
        </div>
      ))}
    </dl>
  );
}
