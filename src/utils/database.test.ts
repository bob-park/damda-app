import assert from 'node:assert/strict';
import { test } from 'node:test';

import {
  type DatabaseDef,
  type RowLike,
  type ViewDef,
  addProperty,
  addView,
  applyView,
  cellText,
  cellValue,
  clearTags,
  defaultDatabase,
  groupRows,
  opsFor,
  otherFilters,
  readDatabase,
  removeProperty,
  removeView,
  tagFacets,
  toggleTag,
  updateProperty,
  updateView,
} from './database.ts';

let seq = 0;
const newId = () => `id${++seq}`;

const db: DatabaseDef = {
  properties: [
    { id: 'title', name: 'Name', type: 'title' },
    { id: 'tags', name: 'Tags', type: 'tags' },
    { id: 'note', name: 'Note', type: 'text' },
    { id: 'when', name: 'When', type: 'date' },
    {
      id: 'status',
      name: 'Status',
      type: 'select',
      options: [
        { id: 'todo', name: 'Todo', color: 'gray' },
        { id: 'done', name: 'Done', color: 'green' },
      ],
    },
    {
      id: 'kinds',
      name: 'Kinds',
      type: 'multiSelect',
      options: [
        { id: 'a', name: 'Alpha', color: 'blue' },
        { id: 'b', name: 'Beta', color: 'red' },
      ],
    },
    { id: 'ok', name: 'OK', type: 'checkbox' },
    { id: 'link', name: 'Link', type: 'url' },
  ],
  views: [{ id: 'v', name: 'Table', type: 'table', visible: ['title', 'status'], filters: [], sorts: [] }],
};

const tags = [
  { id: 't1', name: 'rust' },
  { id: 't2', name: 'k8s' },
];

function row(
  id: string,
  title: string,
  properties: Record<string, unknown> = {},
  extra: Partial<RowLike> = {},
): RowLike {
  return { id, title, tags: [], properties, updatedAt: 0, position: Number(id.replace(/\D/g, '')) || 0, ...extra };
}

const view = (change: Partial<ViewDef>): ViewDef => ({ ...db.views[0], ...change });
const ctx = { tags, locale: 'en' };
const ids = (rows: RowLike[]) => rows.map((r) => r.id);

test('defaultDatabase has a title, a tags multi-select with no options yet, and one table showing both', () => {
  const made = defaultDatabase({ title: 'Name', tags: 'Tags', view: 'Table' }, newId);

  assert.deepEqual(
    made.properties.map((p) => [p.id, p.type, p.name]),
    [
      ['title', 'title', 'Name'],
      ['tags', 'multiSelect', 'Tags'],
    ],
  );
  assert.deepEqual(made.properties[1].options, []);
  // Like any other column it can be removed now; only the title stays.
  assert.equal(removeProperty(made, 'tags').properties.length, 1);
  assert.equal(made.views.length, 1);
  assert.equal(made.views[0].type, 'table');
  assert.deepEqual(made.views[0].visible, ['title', 'tags']);
});

test('readDatabase tolerates garbage and keeps what it does not understand', () => {
  for (const raw of [undefined, 42, 'x', [], {}, { properties: 'x', views: 7 }]) {
    assert.deepEqual(readDatabase(raw), { properties: [], views: [] });
  }

  const read = readDatabase({
    properties: [{ id: 'f', name: 'Sum', type: 'formula', expr: '1+1' }, { name: 'no id' }, 5],
    views: [
      { id: 'c', name: 'Cal', type: 'calendar', by: 'when' },
      { id: 't', name: 'T', type: 'table' },
    ],
  });

  assert.deepEqual(read.properties, [{ id: 'f', name: 'Sum', type: 'formula', expr: '1+1' }]);
  assert.equal(read.views[0].type, 'calendar');
  // Missing arrays of a view are filled in so the rest of the code can rely on them.
  assert.deepEqual([read.views[1].visible, read.views[1].filters, read.views[1].sorts], [[], [], []]);
});

test('cellValue reads each type and turns a value that does not fit into undefined', () => {
  const r = row(
    'r1',
    'Hello',
    {
      note: 'text',
      when: { start: '2026-12-01', end: '2026-12-03' },
      status: 'done',
      kinds: ['a', 'gone', 'b'],
      ok: true,
      link: 'https://example.com',
    },
    { tags: ['t2', 'unknown'] },
  );
  const by = (id: string) => db.properties.find((p) => p.id === id)!;

  assert.equal(cellValue(r, by('title')), 'Hello');
  assert.deepEqual(cellValue(r, by('tags')), ['t2', 'unknown']);
  assert.equal(cellValue(r, by('note')), 'text');
  assert.deepEqual(cellValue(r, by('when')), { start: '2026-12-01', end: '2026-12-03' });
  assert.equal(cellValue(r, by('status')), 'done');
  // An option that was deleted is not shown.
  assert.deepEqual(cellValue(r, by('kinds')), ['a', 'b']);
  assert.equal(cellValue(r, by('ok')), true);
  assert.equal(cellValue(r, by('link')), 'https://example.com');

  const misfit = row('r2', '', { note: 5, when: 'tomorrow', status: 'gone', kinds: 'a', ok: 'yes', link: {} });

  for (const id of ['note', 'when', 'status', 'ok', 'link']) {
    assert.equal(cellValue(misfit, by(id)), undefined, id);
  }

  assert.deepEqual(cellValue(misfit, by('kinds')), []);
  assert.equal(cellValue(row('r3', 'x', { when: { start: '2026-13-45' } }), by('when')), undefined);
  assert.equal(
    cellValue(row('r4', 'x', { when: { start: '2026-12-01', end: 'soon' } }), by('when'))?.toString(),
    '[object Object]',
  );
  assert.equal(cellValue(row('r5', 'x', { f: 'kept' }), { id: 'f', name: 'F', type: 'formula' }), 'kept');
});

test('cellText gives the words a cell shows', () => {
  const r = row(
    'r1',
    'Hello',
    { when: { start: '2026-12-01', end: '2026-12-03' }, status: 'done', kinds: ['b', 'a'], ok: true },
    { tags: ['t2', 't1'] },
  );
  const by = (id: string) => db.properties.find((p) => p.id === id)!;

  assert.equal(cellText(r, by('title'), tags), 'Hello');
  assert.equal(cellText(r, by('tags'), tags), 'k8s, rust');
  assert.equal(cellText(r, by('when'), tags), '2026-12-01 → 2026-12-03');
  assert.equal(cellText(r, by('status'), tags), 'Done');
  assert.equal(cellText(r, by('kinds'), tags), 'Beta, Alpha');
  assert.equal(cellText(r, by('ok'), tags), '✓');
  assert.equal(cellText(row('r2', ''), by('status'), tags), '');
});

test('opsFor offers the operators that make sense for a type', () => {
  assert.deepEqual(opsFor('text'), ['contains', 'notContains', 'isEmpty', 'isNotEmpty']);
  assert.deepEqual(opsFor('select'), ['is', 'isNot', 'isEmpty', 'isNotEmpty']);
  assert.deepEqual(opsFor('multiSelect'), ['contains', 'notContains', 'isEmpty', 'isNotEmpty']);
  assert.deepEqual(opsFor('date'), ['is', 'before', 'after', 'isEmpty', 'isNotEmpty']);
  assert.deepEqual(opsFor('checkbox'), ['checked', 'unchecked']);
  assert.deepEqual(opsFor('formula'), ['contains', 'notContains', 'isEmpty', 'isNotEmpty']);
});

const rows = [
  row(
    'r1',
    'Deploy guide',
    { note: 'Docker compose', when: { start: '2026-12-10' }, status: 'todo', kinds: ['a'], ok: true },
    { tags: ['t1'] },
  ),
  row(
    'r2',
    'Budget',
    { note: 'quarterly', when: { start: '2026-11-01', end: '2026-11-05' }, status: 'done', kinds: ['a', 'b'] },
    { tags: ['t2'] },
  ),
  row('r3', '', { status: 'done' }),
  row('r4', 'docker tips', { kinds: [], ok: false }, { tags: ['t1', 't2'] }),
];

const filtered = (propertyId: string, op: string, value?: string) =>
  ids(applyView(rows, db, view({ filters: [{ propertyId, op, value }] }), ctx));

test('text filters match case-insensitively, on the title too', () => {
  assert.deepEqual(filtered('title', 'contains', 'DOCKER'), ['r4']);
  assert.deepEqual(filtered('note', 'contains', 'docker'), ['r1']);
  assert.deepEqual(filtered('note', 'notContains', 'docker'), ['r2', 'r3', 'r4']);
  assert.deepEqual(filtered('title', 'isEmpty'), ['r3']);
  assert.deepEqual(filtered('note', 'isNotEmpty'), ['r1', 'r2']);
  // An empty needle filters nothing out.
  assert.deepEqual(filtered('note', 'contains', ''), ['r1', 'r2', 'r3', 'r4']);
});

test('select and multi-select filters compare option ids', () => {
  assert.deepEqual(filtered('status', 'is', 'done'), ['r2', 'r3']);
  assert.deepEqual(filtered('status', 'isNot', 'done'), ['r1', 'r4']);
  assert.deepEqual(filtered('status', 'isEmpty'), ['r4']);
  assert.deepEqual(filtered('kinds', 'contains', 'b'), ['r2']);
  assert.deepEqual(filtered('kinds', 'notContains', 'a'), ['r3', 'r4']);
  assert.deepEqual(filtered('kinds', 'isEmpty'), ['r3', 'r4']);
  assert.deepEqual(filtered('tags', 'contains', 't2'), ['r2', 'r4']);
  assert.deepEqual(filtered('tags', 'isEmpty'), ['r3']);
});

test('date and checkbox filters', () => {
  assert.deepEqual(filtered('when', 'before', '2026-12-01'), ['r2']);
  assert.deepEqual(filtered('when', 'after', '2026-12-01'), ['r1']);
  // `is` matches any day of a range.
  assert.deepEqual(filtered('when', 'is', '2026-11-03'), ['r2']);
  assert.deepEqual(filtered('when', 'isEmpty'), ['r3', 'r4']);
  assert.deepEqual(filtered('ok', 'checked'), ['r1']);
  assert.deepEqual(filtered('ok', 'unchecked'), ['r2', 'r3', 'r4']);
});

test('several filters all have to match; a filter on a deleted property or with an unknown operator is ignored', () => {
  const both = view({
    filters: [
      { propertyId: 'status', op: 'is', value: 'done' },
      { propertyId: 'note', op: 'isNotEmpty' },
    ],
  });

  assert.deepEqual(ids(applyView(rows, db, both, ctx)), ['r2']);
  assert.deepEqual(filtered('gone', 'is', 'x'), ['r1', 'r2', 'r3', 'r4']);
  assert.deepEqual(filtered('note', 'matchesRegex', '.*'), ['r1', 'r2', 'r3', 'r4']);
});

test('sorts by several keys, empties last in both directions, ties by position', () => {
  const sorted = (sorts: ViewDef['sorts']) => ids(applyView(rows, db, view({ sorts }), ctx));

  assert.deepEqual(sorted([{ propertyId: 'title', direction: 'asc' }]), ['r2', 'r1', 'r4', 'r3']);
  assert.deepEqual(sorted([{ propertyId: 'title', direction: 'desc' }]), ['r4', 'r1', 'r2', 'r3']);
  assert.deepEqual(sorted([{ propertyId: 'when', direction: 'asc' }]), ['r2', 'r1', 'r3', 'r4']);
  assert.deepEqual(sorted([{ propertyId: 'when', direction: 'desc' }]), ['r1', 'r2', 'r3', 'r4']);
  assert.deepEqual(
    sorted([
      { propertyId: 'status', direction: 'asc' },
      { propertyId: 'title', direction: 'desc' },
    ]),
    // Option order (todo, done), then title Z→A within "done" with the untitled row last, then no status.
    ['r1', 'r2', 'r3', 'r4'],
  );
  assert.deepEqual(sorted([{ propertyId: 'ok', direction: 'desc' }]), ['r1', 'r2', 'r3', 'r4']);
  assert.deepEqual(sorted([{ propertyId: 'gone', direction: 'asc' }]), ['r1', 'r2', 'r3', 'r4']);
  // Without a sort, rows keep their position order whatever order they arrive in.
  assert.deepEqual(ids(applyView([rows[2], rows[0], rows[3], rows[1]], db, view({}), ctx)), ['r1', 'r2', 'r3', 'r4']);
});

test('text sorts in the order of the app language', () => {
  const korean = [row('r1', '하늘'), row('r2', '가을'), row('r3', 'apple'), row('r4', '나무')];
  const sorted = applyView(korean, db, view({ sorts: [{ propertyId: 'title', direction: 'asc' }] }), {
    tags,
    locale: 'ko',
  });

  assert.deepEqual(
    sorted.map((r) => r.title).filter((t) => t !== 'apple'),
    ['가을', '나무', '하늘'],
  );
});

test('groupRows makes one group per option in option order, then the rows without one', () => {
  const groups = groupRows(rows, db, view({ groupBy: 'status' }), 'None');

  assert.deepEqual(
    groups.map((g) => [g.key, g.label, g.color, ids(g.rows)]),
    [
      ['todo', 'Todo', 'gray', ['r1']],
      ['done', 'Done', 'green', ['r2', 'r3']],
      ['', 'None', undefined, ['r4']],
    ],
  );

  // A row pointing at a deleted option lands in "none"; an option without rows still shows.
  const odd = groupRows([row('x1', 'a', { status: 'gone' })], db, view({ groupBy: 'status' }), 'None');

  assert.deepEqual(
    odd.map((g) => [g.key, ids(g.rows)]),
    [
      ['todo', []],
      ['done', []],
      ['', ['x1']],
    ],
  );
});

test('groupRows gives one group when there is nothing valid to group by', () => {
  for (const groupBy of [undefined, 'note', 'gone']) {
    const groups = groupRows(rows, db, view({ groupBy }), 'None');

    assert.equal(groups.length, 1);
    assert.deepEqual(ids(groups[0].rows), ['r1', 'r2', 'r3', 'r4']);
  }
});

test('addProperty appends a property and shows it in every view', () => {
  const next = addProperty(db, 'select', 'Priority', newId);
  const added = next.properties.at(-1)!;

  assert.deepEqual([added.name, added.type, added.options], ['Priority', 'select', []]);
  assert.ok(next.views[0].visible.includes(added.id));
  assert.equal(db.properties.length, 8);
  assert.equal(addProperty(db, 'text', 'Plain', newId).properties.at(-1)!.options, undefined);
});

test('updateProperty renames, retypes and sets options, but title and tags keep their type', () => {
  const renamed = updateProperty(db, 'note', { name: 'Memo', type: 'url' });

  assert.deepEqual(
    renamed.properties.find((p) => p.id === 'note'),
    { id: 'note', name: 'Memo', type: 'url' },
  );
  assert.equal(updateProperty(db, 'title', { type: 'text', name: 'Subject' }).properties[0].type, 'title');
  assert.equal(updateProperty(db, 'title', { type: 'text', name: 'Subject' }).properties[0].name, 'Subject');
  assert.equal(updateProperty(db, 'tags', { type: 'text' }).properties[1].type, 'tags');
  assert.equal(updateProperty(db, 'gone', { name: 'x' }), db);
});

test('removeProperty takes the property out of the definition and of every view, and refuses title and tags', () => {
  const used: DatabaseDef = {
    ...db,
    views: [
      view({
        visible: ['title', 'status', 'note'],
        filters: [
          { propertyId: 'status', op: 'is', value: 'done' },
          { propertyId: 'note', op: 'isNotEmpty' },
        ],
        sorts: [{ propertyId: 'status', direction: 'asc' }],
        groupBy: 'status',
        widths: { status: 120, note: 200 },
      }),
    ],
  };
  const next = removeProperty(used, 'status');

  assert.equal(
    next.properties.some((p) => p.id === 'status'),
    false,
  );
  assert.deepEqual(next.views[0].visible, ['title', 'note']);
  assert.deepEqual(next.views[0].filters, [{ propertyId: 'note', op: 'isNotEmpty' }]);
  assert.deepEqual(next.views[0].sorts, []);
  assert.equal(next.views[0].groupBy, undefined);
  assert.deepEqual(next.views[0].widths, { note: 200 });
  assert.equal(removeProperty(db, 'title'), db);
  assert.equal(removeProperty(db, 'tags'), db);
});

test('views can be added, changed and removed, but the last one stays', () => {
  const two = addView(db, 'board', 'Board', newId);

  assert.equal(two.views.length, 2);
  assert.deepEqual([two.views[1].type, two.views[1].name, two.views[1].visible], ['board', 'Board', ['title']]);
  // A new board groups by the first select property, so it shows columns straight away.
  assert.equal(two.views[1].groupBy, 'status');
  assert.equal(addView(db, 'list', 'List', newId).views[1].groupBy, undefined);

  const renamed = updateView(two, two.views[1].id, { name: 'Kanban', groupBy: undefined });

  assert.equal(renamed.views[1].name, 'Kanban');
  assert.equal(renamed.views[1].groupBy, undefined);
  assert.equal(removeView(two, two.views[1].id).views.length, 1);
  assert.equal(removeView(db, 'v'), db);
});

test('a filter whose operator no longer fits the property type is ignored', () => {
  // "When" was a date with a "before" filter, "OK" a checkbox with "checked"; both became text.
  const retyped: DatabaseDef = {
    ...db,
    properties: db.properties.map((p) => (p.id === 'when' || p.id === 'ok' ? { ...p, type: 'text' } : p)),
  };
  const all = ['r1', 'r2', 'r3', 'r4'];

  assert.deepEqual(
    ids(applyView(rows, retyped, view({ filters: [{ propertyId: 'when', op: 'before', value: '2026-12-01' }] }), ctx)),
    all,
  );
  assert.deepEqual(ids(applyView(rows, retyped, view({ filters: [{ propertyId: 'ok', op: 'checked' }] }), ctx)), all);
  // A text filter left on a property that became a checkbox.
  const toCheckbox: DatabaseDef = {
    ...db,
    properties: db.properties.map((p) => (p.id === 'note' ? { ...p, type: 'checkbox' } : p)),
  };

  assert.deepEqual(
    ids(applyView(rows, toCheckbox, view({ filters: [{ propertyId: 'note', op: 'contains', value: 'x' }] }), ctx)),
    all,
  );
});

test('a filter on an option or tag that no longer exists is ignored', () => {
  const all = ['r1', 'r2', 'r3', 'r4'];

  assert.deepEqual(filtered('status', 'is', 'deleted-option'), all);
  assert.deepEqual(filtered('status', 'isNot', 'deleted-option'), all);
  assert.deepEqual(filtered('kinds', 'contains', 'deleted-option'), all);
  assert.deepEqual(filtered('tags', 'contains', 'deleted-tag'), all);
  // A tag that exists still filters.
  assert.deepEqual(filtered('tags', 'notContains', 't1'), ['r2', 'r3']);
});

const anyOf = (propertyId: string, values: string[]) =>
  ids(applyView(rows, db, view({ filters: [{ propertyId, op: 'anyOf', values }] }), ctx));

test('anyOf keeps rows that hold any of the options', () => {
  assert.deepEqual(anyOf('kinds', ['b']), ['r2']);
  assert.deepEqual(anyOf('kinds', ['a', 'b']), ['r1', 'r2']);
  assert.deepEqual(anyOf('status', ['todo', 'done']), ['r1', 'r2', 'r3']);
  // Nothing chosen, or only options that no longer exist: no filter at all.
  assert.deepEqual(anyOf('kinds', []), ['r1', 'r2', 'r3', 'r4']);
  assert.deepEqual(anyOf('kinds', ['gone']), ['r1', 'r2', 'r3', 'r4']);
  assert.deepEqual(anyOf('kinds', ['gone', 'b']), ['r2']);
  // On a property that has no options to choose from, the rule means nothing.
  assert.deepEqual(anyOf('note', ['a']), ['r1', 'r2', 'r3', 'r4']);
});

test('anyOf on one property and another filter both have to match', () => {
  const both = view({
    filters: [
      { propertyId: 'kinds', op: 'anyOf', values: ['a', 'b'] },
      { propertyId: 'status', op: 'anyOf', values: ['done'] },
    ],
  });

  assert.deepEqual(ids(applyView(rows, db, both, ctx)), ['r2']);
});

test('tagFacets lists select and multi-select options with what is checked and how many rows hold each', () => {
  const facets = tagFacets(
    db,
    view({
      filters: [
        { propertyId: 'kinds', op: 'anyOf', values: ['b'] },
        { propertyId: 'status', op: 'is', value: 'done' },
      ],
    }),
    rows,
  );

  assert.deepEqual(
    facets.map((f) => [f.propertyId, f.optionId, f.selected, f.count]),
    [
      ['status', 'todo', false, 1],
      ['status', 'done', true, 2],
      ['kinds', 'a', false, 2],
      ['kinds', 'b', true, 1],
    ],
  );
  assert.deepEqual([facets[3].propertyName, facets[3].name, facets[3].color], ['Kinds', 'Beta', 'red']);
});

test('toggleTag folds a property’s tag filters into one anyOf and leaves the rest alone', () => {
  const start = view({
    filters: [
      { propertyId: 'note', op: 'isNotEmpty' },
      { propertyId: 'kinds', op: 'contains', value: 'a' },
      { propertyId: 'kinds', op: 'contains', value: 'b' },
    ],
  });

  // Unchecking b: the two imported filters become one.
  assert.deepEqual(toggleTag(db, start, 'kinds', 'b'), [
    { propertyId: 'note', op: 'isNotEmpty' },
    { propertyId: 'kinds', op: 'anyOf', values: ['a'] },
  ]);
  // Checking in another property appends.
  assert.deepEqual(toggleTag(db, start, 'status', 'done').at(-1), {
    propertyId: 'status',
    op: 'anyOf',
    values: ['done'],
  });
  // Unchecking the last one removes the filter.
  assert.deepEqual(
    toggleTag(db, view({ filters: [{ propertyId: 'kinds', op: 'anyOf', values: ['a'] }] }), 'kinds', 'a'),
    [],
  );
  // Values keep option order, not click order.
  assert.deepEqual(
    toggleTag(db, view({ filters: [{ propertyId: 'kinds', op: 'anyOf', values: ['b'] }] }), 'kinds', 'a'),
    [{ propertyId: 'kinds', op: 'anyOf', values: ['a', 'b'] }],
  );
});

test('clearTags removes tag filters only; otherFilters lists the rest with their index', () => {
  const v = view({
    filters: [
      { propertyId: 'kinds', op: 'anyOf', values: ['a'] },
      { propertyId: 'note', op: 'contains', value: 'x' },
      { propertyId: 'status', op: 'is', value: 'done' },
      { propertyId: 'kinds', op: 'notContains', value: 'a' },
      { propertyId: 'gone', op: 'is', value: 'x' },
    ],
  });

  assert.deepEqual(
    clearTags(db, v).map((f) => f.op),
    ['contains', 'notContains', 'is'],
  );
  assert.deepEqual(
    otherFilters(db, v).map((f) => [f.index, f.filter.op]),
    [
      [1, 'contains'],
      [3, 'notContains'],
    ],
  );
});

test('otherFilters leaves out a rule that was never given a value: it filters nothing', () => {
  const v = view({
    filters: [
      { propertyId: 'kinds', op: 'contains' },
      { propertyId: 'title', op: 'contains', value: '' },
      { propertyId: 'note', op: 'isEmpty' },
      { propertyId: 'ok', op: 'checked' },
    ],
  });

  assert.deepEqual(
    otherFilters(db, v).map((f) => f.index),
    [2, 3],
  );
});
