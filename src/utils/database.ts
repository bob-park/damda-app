/**
 * What a database means: property types, the value a cell holds, and how a view filters,
 * sorts and groups its rows. Pure functions over plain data; Rust only stores the JSON.
 *
 * Everything here tolerates data it does not understand (another version's property types,
 * operators, values that do not fit): such data is shown as plain text or ignored, never
 * dropped and never a reason to throw.
 */

export type PropertyType = 'title' | 'text' | 'date' | 'select' | 'multiSelect' | 'checkbox' | 'url' | 'tags';

export interface SelectOption {
  id: string;
  name: string;
  /** A tag color name (`src/utils/tagColors.ts`). */
  color: string;
}

export interface PropertyDef {
  id: string;
  name: string;
  type: PropertyType | (string & {});
  options?: SelectOption[];
}

export type FilterOp =
  | 'contains'
  | 'notContains'
  | 'is'
  | 'isNot'
  | 'isEmpty'
  | 'isNotEmpty'
  | 'before'
  | 'after'
  | 'checked'
  | 'unchecked'
  | 'anyOf';

export interface Filter {
  propertyId: string;
  op: FilterOp | (string & {});
  value?: string;
  /** Option ids, for `anyOf`: the row passes when it holds any of them. */
  values?: string[];
}

export interface Sort {
  propertyId: string;
  direction: 'asc' | 'desc';
}

export interface ViewDef {
  id: string;
  name: string;
  type: 'table' | 'list' | 'board' | (string & {});
  /** Property ids shown, in order. */
  visible: string[];
  filters: Filter[];
  sorts: Sort[];
  /** A select property the rows are grouped by (the columns of a board). */
  groupBy?: string;
  /** Column widths of the table, in pixels. */
  widths?: Record<string, number>;
}

export interface DatabaseDef {
  properties: PropertyDef[];
  views: ViewDef[];
}

/** A calendar day, or a range of days. `YYYY-MM-DD`, so text order is date order. */
export interface DateValue {
  start: string;
  end?: string;
}

/** The parts of a row page the views read. */
export interface RowLike {
  id: string;
  title: string;
  tags: string[];
  properties: Record<string, unknown>;
  updatedAt: number;
  position: number;
}

export interface TagLike {
  id: string;
  name: string;
}

export type CellValue = string | boolean | string[] | DateValue | undefined;

const isRecord = (value: unknown): value is Record<string, unknown> =>
  typeof value === 'object' && value !== null && !Array.isArray(value);

const hasId = (value: unknown): value is Record<string, unknown> & { id: string } =>
  isRecord(value) && typeof value.id === 'string';

/** A new database: a title, a tags column (multi-select), and one table showing both. */
export function defaultDatabase(
  names: { title: string; tags: string; view: string },
  newId: () => string,
): DatabaseDef {
  return {
    properties: [
      { id: 'title', name: names.title, type: 'title' },
      // A column like any other, as in Notion: its options belong to this database.
      { id: 'tags', name: names.tags, type: 'multiSelect', options: [] },
    ],
    views: [{ id: newId(), name: names.view, type: 'table', visible: ['title', 'tags'], filters: [], sorts: [] }],
  };
}

/**
 * Reads whatever the page file holds. Missing arrays become empty, entries without an id are
 * dropped, and everything else is kept as it is, including fields this version does not know.
 */
export function readDatabase(raw: unknown): DatabaseDef {
  const root = isRecord(raw) ? raw : {};
  const list = (value: unknown) => (Array.isArray(value) ? value.filter(hasId) : []);

  return {
    properties: list(root.properties) as unknown as PropertyDef[],
    views: list(root.views).map((view) => ({
      ...view,
      visible: Array.isArray(view.visible) ? view.visible : [],
      filters: Array.isArray(view.filters) ? view.filters.filter(isRecord) : [],
      sorts: Array.isArray(view.sorts) ? view.sorts.filter(isRecord) : [],
    })) as unknown as ViewDef[],
  };
}

const DAY = /^(\d{4})-(\d{2})-(\d{2})$/;

/** True for a real calendar day written `YYYY-MM-DD`. */
function isDay(value: unknown): value is string {
  const match = typeof value === 'string' ? DAY.exec(value) : undefined;

  if (!match) {
    return false;
  }

  const [year, month, day] = [Number(match[1]), Number(match[2]), Number(match[3])];
  const date = new Date(Date.UTC(year, month - 1, day));

  return date.getUTCFullYear() === year && date.getUTCMonth() === month - 1 && date.getUTCDate() === day;
}

/**
 * The value a cell shows and edits, normalised for the property's type. A stored value that
 * does not fit the type (it was written when the property had another type, say) is
 * undefined, so the cell is simply empty.
 */
export function cellValue(row: RowLike, property: PropertyDef): CellValue {
  const raw = row.properties[property.id];
  const optionIds = (property.options ?? []).map((option) => option.id);

  switch (property.type) {
    case 'title':
      return row.title;
    case 'tags':
      return row.tags;
    case 'checkbox':
      return typeof raw === 'boolean' ? raw : undefined;
    case 'select':
      return typeof raw === 'string' && optionIds.includes(raw) ? raw : undefined;
    case 'multiSelect':
      return Array.isArray(raw)
        ? raw.filter((id): id is string => typeof id === 'string' && optionIds.includes(id))
        : [];
    case 'date':
      if (!isRecord(raw) || !isDay(raw.start)) {
        return undefined;
      }

      return isDay(raw.end) ? { start: raw.start, end: raw.end } : { start: raw.start };
    default:
      // text, url, and any type this version does not know: shown as the text it holds.
      return typeof raw === 'string' ? raw : undefined;
  }
}

/** The words a cell shows: for plain display, text filters and sorting. */
export function cellText(row: RowLike, property: PropertyDef, tags: TagLike[]): string {
  const value = cellValue(row, property);
  const optionName = (id: string) => property.options?.find((option) => option.id === id)?.name ?? '';

  if (value === undefined) {
    return '';
  }

  if (typeof value === 'boolean') {
    return value ? '✓' : '';
  }

  if (typeof value === 'string') {
    return property.type === 'select' ? optionName(value) : value;
  }

  if (Array.isArray(value)) {
    const names =
      property.type === 'tags'
        ? value.flatMap((id) => tags.find((tag) => tag.id === id)?.name ?? [])
        : value.map(optionName);

    return names.filter(Boolean).join(', ');
  }

  return value.end ? `${value.start} → ${value.end}` : value.start;
}

/** The filter operators offered for a property type. */
export function opsFor(type: string): FilterOp[] {
  switch (type) {
    case 'select':
      return ['is', 'isNot', 'isEmpty', 'isNotEmpty'];
    case 'date':
      return ['is', 'before', 'after', 'isEmpty', 'isNotEmpty'];
    case 'checkbox':
      return ['checked', 'unchecked'];
    default:
      return ['contains', 'notContains', 'isEmpty', 'isNotEmpty'];
  }
}

function isEmpty(value: CellValue): boolean {
  if (value === undefined) {
    return true;
  }

  if (typeof value === 'string') {
    return value.trim() === '';
  }

  return Array.isArray(value) && value.length === 0;
}

/** Operators that compare against nothing. */
const NO_VALUE_OPS: string[] = ['isEmpty', 'isNotEmpty', 'checked', 'unchecked'];

const isTagProperty = (property: PropertyDef) => property.type === 'select' || property.type === 'multiSelect';

/**
 * The option ids a filter asks for, when it is a "tag filter" of this property: `anyOf`, or
 * the single-option rule an older view or a Notion import holds (`contains` on a multi-select,
 * `is` on a select). Undefined for every other filter.
 */
function chosenIds(property: PropertyDef, filter: Filter): string[] | undefined {
  if (filter.propertyId !== property.id || !isTagProperty(property)) {
    return undefined;
  }

  if (filter.op === 'anyOf') {
    return Array.isArray(filter.values) ? filter.values : [];
  }

  return filter.op === (property.type === 'multiSelect' ? 'contains' : 'is') && filter.value
    ? [filter.value]
    : undefined;
}

/** Whether a row passes one filter. An operator or value that makes no sense passes everything. */
function matches(row: RowLike, property: PropertyDef, filter: Filter, tags: TagLike[]): boolean {
  const value = cellValue(row, property);
  const needle = filter.value ?? '';

  if (filter.op === 'anyOf') {
    // Options deleted since are ignored; with none left, or on a property without options,
    // the rule no longer means anything.
    const chosen = chosenIds(property, filter)?.filter((id) => property.options?.some((o) => o.id === id)) ?? [];

    if (chosen.length === 0) {
      return true;
    }

    return Array.isArray(value) ? chosen.some((id) => value.includes(id)) : chosen.some((id) => id === value);
  }

  // The property changed type since the filter was made: the rule no longer means anything.
  if (!opsFor(property.type).some((op) => op === filter.op)) {
    return true;
  }

  // Likewise a rule about an option or a tag that has been deleted since.
  const known =
    property.type === 'select' || property.type === 'multiSelect'
      ? (property.options ?? []).map((option) => option.id)
      : property.type === 'tags'
        ? tags.map((tag) => tag.id)
        : undefined;

  if (known && needle !== '' && !known.includes(needle)) {
    return true;
  }

  switch (filter.op) {
    case 'isEmpty':
      return isEmpty(value);
    case 'isNotEmpty':
      return !isEmpty(value);
    case 'checked':
      return value === true;
    case 'unchecked':
      return value !== true;
    default:
  }

  // Every other operator compares against a value; without one there is nothing to filter by.
  if (needle === '') {
    return true;
  }

  switch (filter.op) {
    case 'contains':
    case 'notContains': {
      const found = Array.isArray(value)
        ? value.includes(needle)
        : cellText(row, property, tags).toLowerCase().includes(needle.toLowerCase());

      return filter.op === 'contains' ? found : !found;
    }
    case 'is':
    case 'isNot': {
      if (isRecord(value) && 'start' in value) {
        const date = value as DateValue;
        const inRange = date.start <= needle && needle <= (date.end ?? date.start);

        return filter.op === 'is' ? inRange : !inRange;
      }

      return filter.op === 'is' ? value === needle : value !== needle;
    }
    case 'before':
      return isRecord(value) && 'start' in value && (value as DateValue).start < needle;
    case 'after':
      return isRecord(value) && 'start' in value && (value as DateValue).start > needle;
    default:
      return true;
  }
}

/** One tag the filter list offers: an option of a select or multi-select property. */
export interface TagFacet {
  propertyId: string;
  propertyName: string;
  optionId: string;
  name: string;
  color: string;
  /** The view filters by it. */
  selected: boolean;
  /** How many of the rows hold it. */
  count: number;
}

/** Every tag of the database, in property then option order, for the filter list. */
export function tagFacets(db: DatabaseDef, view: ViewDef, rows: RowLike[]): TagFacet[] {
  return db.properties.filter(isTagProperty).flatMap((property) => {
    const selected = view.filters.flatMap((filter) => chosenIds(property, filter) ?? []);

    return (property.options ?? []).map((option) => ({
      propertyId: property.id,
      propertyName: property.name,
      optionId: option.id,
      name: option.name,
      color: option.color,
      selected: selected.includes(option.id),
      count: rows.filter((row) => {
        const value = cellValue(row, property);

        return Array.isArray(value) ? value.includes(option.id) : value === option.id;
      }).length,
    }));
  });
}

/**
 * The view's filters after a tag is checked or unchecked. The property's tag filters become
 * one `anyOf` where the first of them stood (at the end if there was none), or nothing when
 * no tag is left. Other filters are untouched.
 */
export function toggleTag(db: DatabaseDef, view: ViewDef, propertyId: string, optionId: string): Filter[] {
  const property = db.properties.find((item) => item.id === propertyId);

  if (!property || !isTagProperty(property)) {
    return view.filters;
  }

  const before = view.filters.flatMap((filter) => chosenIds(property, filter) ?? []);
  const chosen = before.includes(optionId) ? before.filter((id) => id !== optionId) : [...before, optionId];
  // In option order, and without options that no longer exist.
  const values = (property.options ?? []).map((option) => option.id).filter((id) => chosen.includes(id));
  const merged: Filter[] = values.length > 0 ? [{ propertyId, op: 'anyOf', values }] : [];
  const first = view.filters.findIndex((filter) => chosenIds(property, filter) !== undefined);
  const rest = view.filters.flatMap((filter, index) =>
    index === first ? merged : chosenIds(property, filter) !== undefined ? [] : [filter],
  );

  return first < 0 ? [...rest, ...merged] : rest;
}

/** The view's filters without any tag filter. */
export function clearTags(db: DatabaseDef, view: ViewDef): Filter[] {
  return view.filters.filter((filter) => !db.properties.some((property) => chosenIds(property, filter) !== undefined));
}

/**
 * The filters that narrow the rows but are not a checked tag (a title, a date, "is empty", …),
 * with their place in `view.filters`. They still apply, so the list shows them with a way to
 * remove.
 */
export function otherFilters(
  db: DatabaseDef,
  view: ViewDef,
): { index: number; filter: Filter; property: PropertyDef }[] {
  return view.filters.flatMap((filter, index) => {
    const property = db.properties.find((item) => item.id === filter.propertyId);

    // A rule waiting for a value it never got passes every row: nothing to show or remove.
    const inert = !NO_VALUE_OPS.includes(filter.op) && !filter.value;

    return property && !inert && chosenIds(property, filter) === undefined ? [{ index, filter, property }] : [];
  });
}

/** A comparable key for sorting; undefined means "empty", which always sorts last. */
function sortKey(row: RowLike, property: PropertyDef, tags: TagLike[]): string | number | undefined {
  const value = cellValue(row, property);

  if (property.type === 'checkbox') {
    return value === true ? 1 : 0;
  }

  if (property.type === 'select') {
    const index = (property.options ?? []).findIndex((option) => option.id === value);

    return index < 0 ? undefined : index;
  }

  if (isRecord(value) && 'start' in value) {
    return (value as DateValue).start;
  }

  const text = cellText(row, property, tags).trim();

  return text === '' ? undefined : text;
}

/**
 * The rows a view shows, in its order: filters applied (all must match), then sorted by the
 * view's sort keys, with the row's own position as the last key. A filter or sort that names
 * a property the database no longer has is skipped.
 */
export function applyView(
  rows: RowLike[],
  db: DatabaseDef,
  view: ViewDef,
  ctx: { tags: TagLike[]; locale: string },
): RowLike[] {
  const property = (id: string) => db.properties.find((item) => item.id === id);
  const collator = new Intl.Collator(ctx.locale, { sensitivity: 'base', numeric: true });

  const kept = rows.filter((row) =>
    view.filters.every((filter) => {
      const target = property(filter.propertyId);

      return !target || matches(row, target, filter, ctx.tags);
    }),
  );

  const sorts = view.sorts.flatMap((sort) => {
    const target = property(sort.propertyId);

    return target ? [{ target, sign: sort.direction === 'desc' ? -1 : 1 }] : [];
  });

  return [...kept].sort((a, b) => {
    for (const { target, sign } of sorts) {
      const [x, y] = [sortKey(a, target, ctx.tags), sortKey(b, target, ctx.tags)];

      if (x === undefined || y === undefined) {
        if (x !== y) {
          // Empty goes last whichever way the column is sorted.
          return x === undefined ? 1 : -1;
        }

        continue;
      }

      const order = typeof x === 'number' && typeof y === 'number' ? x - y : collator.compare(String(x), String(y));

      if (order !== 0) {
        return order * sign;
      }
    }

    return a.position - b.position || a.id.localeCompare(b.id);
  });
}

export interface Group {
  /** The option id, or '' for the rows without one (and for the single group of an ungrouped view). */
  key: string;
  label: string;
  color?: string;
  rows: RowLike[];
}

/**
 * Splits rows by the view's `groupBy` select property: one group per option in option order
 * (empty ones included), then the rows with no option. Without a select property to group by
 * there is one group holding every row.
 */
export function groupRows(rows: RowLike[], db: DatabaseDef, view: ViewDef, noneLabel: string): Group[] {
  const property = db.properties.find((item) => item.id === view.groupBy && item.type === 'select');

  if (!property) {
    return [{ key: '', label: '', rows }];
  }

  const options = property.options ?? [];

  return [
    ...options.map((option) => ({
      key: option.id,
      label: option.name,
      color: option.color,
      rows: rows.filter((row) => cellValue(row, property) === option.id),
    })),
    { key: '', label: noneLabel, color: undefined, rows: rows.filter((row) => cellValue(row, property) === undefined) },
  ];
}

const hasOptions = (type: string) => type === 'select' || type === 'multiSelect';

/** Appends a property and shows it in every view. */
export function addProperty(db: DatabaseDef, type: PropertyType, name: string, newId: () => string): DatabaseDef {
  const property: PropertyDef = { id: newId(), name, type, ...(hasOptions(type) ? { options: [] } : {}) };

  return {
    ...db,
    properties: [...db.properties, property],
    views: db.views.map((view) => ({ ...view, visible: [...view.visible, property.id] })),
  };
}

/** Changes a property's name, type or options. The title and the tags property keep their type. */
export function updateProperty(
  db: DatabaseDef,
  id: string,
  change: Partial<Pick<PropertyDef, 'name' | 'type' | 'options'>>,
): DatabaseDef {
  if (!db.properties.some((property) => property.id === id)) {
    return db;
  }

  return {
    ...db,
    properties: db.properties.map((property) => {
      if (property.id !== id) {
        return property;
      }

      const fixed = property.type === 'title' || property.type === 'tags';
      const next = { ...property, ...change, type: fixed ? property.type : (change.type ?? property.type) };

      // A property that becomes a select starts with no options rather than none at all.
      return hasOptions(next.type) && !next.options ? { ...next, options: [] } : next;
    }),
  };
}

/**
 * Removes a property from the definition and from every view that used it. The values stay
 * in the row files. The title and the tags property cannot be removed.
 */
export function removeProperty(db: DatabaseDef, id: string): DatabaseDef {
  const property = db.properties.find((item) => item.id === id);

  if (!property || property.type === 'title' || property.type === 'tags') {
    return db;
  }

  return {
    ...db,
    properties: db.properties.filter((item) => item.id !== id),
    views: db.views.map((view) => ({
      ...view,
      visible: view.visible.filter((item) => item !== id),
      filters: view.filters.filter((filter) => filter.propertyId !== id),
      sorts: view.sorts.filter((sort) => sort.propertyId !== id),
      groupBy: view.groupBy === id ? undefined : view.groupBy,
      widths: view.widths && Object.fromEntries(Object.entries(view.widths).filter(([key]) => key !== id)),
    })),
  };
}

/** Adds a view showing the title. A board starts grouped by the first select property. */
export function addView(
  db: DatabaseDef,
  type: 'table' | 'list' | 'board',
  name: string,
  newId: () => string,
): DatabaseDef {
  const groupBy = type === 'board' ? db.properties.find((property) => property.type === 'select')?.id : undefined;

  return {
    ...db,
    views: [...db.views, { id: newId(), name, type, visible: ['title'], filters: [], sorts: [], groupBy }],
  };
}

export function updateView(db: DatabaseDef, id: string, change: Partial<Omit<ViewDef, 'id'>>): DatabaseDef {
  return { ...db, views: db.views.map((view) => (view.id === id ? { ...view, ...change } : view)) };
}

/** Removes a view; a database always keeps at least one. */
export function removeView(db: DatabaseDef, id: string): DatabaseDef {
  if (db.views.length <= 1 || !db.views.some((view) => view.id === id)) {
    return db;
  }

  return { ...db, views: db.views.filter((view) => view.id !== id) };
}
