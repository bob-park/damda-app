import type { PageMeta } from '@/domain/pages/apis/pages.dto';

import assert from 'node:assert/strict';
import { test } from 'node:test';

import { ancestorIds, buildTree, displayTitle, dropTarget, moveTarget, visibleRows } from './pageTree.ts';

function page(id: string, parentId?: string, position = 1): PageMeta {
  return {
    id,
    workspaceId: 'w',
    parentId,
    title: id,
    kind: 'page',
    position,
    createdAt: 0,
    updatedAt: 0,
    tags: [],
    properties: {},
  };
}

test('sorts siblings by position and nests children', () => {
  const tree = buildTree([page('b', undefined, 2), page('a', undefined, 1), page('a2', 'a', 2), page('a1', 'a', 1)]);

  assert.deepEqual(
    tree.map((n) => n.page.id),
    ['a', 'b'],
  );
  assert.deepEqual(
    tree[0].children.map((n) => [n.page.id, n.depth]),
    [
      ['a1', 1],
      ['a2', 1],
    ],
  );
  assert.equal(tree[0].depth, 0);
});

test('a page with a missing parent becomes a root', () => {
  const tree = buildTree([page('a'), page('orphan', 'not-synced-yet', 5), page('kid', 'orphan')]);

  assert.deepEqual(
    tree.map((n) => n.page.id),
    ['a', 'orphan'],
  );
  assert.deepEqual(
    tree[1].children.map((n) => n.page.id),
    ['kid'],
  );
});

test('a parent cycle (a→b→a) yields both pages once, as roots, without looping', () => {
  const pages = [page('a', 'b', 1), page('b', 'a', 2), page('c', 'b', 1)];
  const tree = buildTree(pages);

  assert.deepEqual(
    tree.map((n) => [n.page.id, n.children.map((c) => c.page.id)]),
    [
      ['a', []],
      ['b', ['c']],
    ],
  );
  assert.deepEqual(ancestorIds(pages, 'a'), ['b']);
});

test('ancestorIds lists parents nearest first', () => {
  const pages = [page('a'), page('b', 'a'), page('c', 'b')];

  assert.deepEqual(ancestorIds(pages, 'c'), ['b', 'a']);
  assert.deepEqual(ancestorIds(pages, 'a'), []);
  assert.deepEqual(ancestorIds(pages, 'missing'), []);
});

test('displayTitle falls back for empty and whitespace titles', () => {
  assert.equal(displayTitle('', 'Untitled'), 'Untitled');
  assert.equal(displayTitle('   ', 'Untitled'), 'Untitled');
  assert.equal(displayTitle('Tips', 'Untitled'), 'Tips');
});

test('visibleRows lists expanded branches only, in display order', () => {
  const tree = buildTree([page('a'), page('a1', 'a'), page('a1x', 'a1'), page('b', undefined, 2)]);

  assert.deepEqual(
    visibleRows(tree, new Set()).map((n) => n.page.id),
    ['a', 'b'],
  );
  assert.deepEqual(
    visibleRows(tree, new Set(['a'])).map((n) => n.page.id),
    ['a', 'a1', 'b'],
  );
});

test('moveTarget computes up, down, indent and outdent', () => {
  const pages = [page('a', undefined, 1), page('b', undefined, 2), page('c', undefined, 3), page('b1', 'b', 1)];

  assert.deepEqual(moveTarget(pages, 'b', 'up'), { parentId: undefined, beforeId: 'a' });
  assert.deepEqual(moveTarget(pages, 'b', 'down'), { parentId: undefined, beforeId: undefined });
  assert.deepEqual(moveTarget(pages, 'a', 'down'), { parentId: undefined, beforeId: 'c' });
  assert.deepEqual(moveTarget(pages, 'b', 'indent'), { parentId: 'a', beforeId: undefined });
  assert.deepEqual(moveTarget(pages, 'b1', 'outdent'), { parentId: undefined, beforeId: 'c' });
});

test('moveTarget is undefined when the move is impossible', () => {
  const pages = [page('a', undefined, 1), page('b', undefined, 2)];

  assert.equal(moveTarget(pages, 'a', 'up'), undefined);
  assert.equal(moveTarget(pages, 'b', 'down'), undefined);
  assert.equal(moveTarget(pages, 'a', 'indent'), undefined);
  assert.equal(moveTarget(pages, 'a', 'outdent'), undefined);
  assert.equal(moveTarget(pages, 'missing', 'up'), undefined);
});

test('dropTarget places before, after and inside the target row', () => {
  const pages = [page('a', undefined, 1), page('b', undefined, 2), page('c', undefined, 3), page('b1', 'b', 1)];

  assert.deepEqual(dropTarget(pages, 'c', 'a', 'before'), { parentId: undefined, beforeId: 'a' });
  assert.deepEqual(dropTarget(pages, 'a', 'b1', 'before'), { parentId: 'b', beforeId: 'b1' });
  assert.deepEqual(dropTarget(pages, 'c', 'a', 'after'), { parentId: undefined, beforeId: 'b' });
  assert.deepEqual(dropTarget(pages, 'a', 'c', 'after'), { parentId: undefined, beforeId: undefined });
  assert.deepEqual(dropTarget(pages, 'c', 'a', 'inside'), { parentId: 'a', beforeId: undefined });
});

test('dropTarget skips the dragged page when it is the next sibling, and ignores a drop on itself', () => {
  const pages = [page('a', undefined, 1), page('b', undefined, 2), page('c', undefined, 3)];

  assert.deepEqual(dropTarget(pages, 'b', 'a', 'after'), { parentId: undefined, beforeId: 'c' });
  assert.equal(dropTarget(pages, 'a', 'a', 'inside'), undefined);
});

test('an orphan dropped next to a root page gets no parent', () => {
  const pages = [page('a'), page('orphan', 'gone', 2)];

  assert.deepEqual(dropTarget(pages, 'a', 'orphan', 'before'), { parentId: undefined, beforeId: 'orphan' });
});

test('rows of a database are left out of the tree', () => {
  const pages = [
    page('a'),
    { ...page('db', undefined, 2), kind: 'database' as const },
    page('row1', 'db'),
    page('row1child', 'row1'),
    { ...page('inner', 'a'), kind: 'database' as const },
    page('row2', 'inner'),
  ];
  const tree = buildTree(pages);

  assert.deepEqual(
    tree.map((n) => [n.page.id, n.children.map((c) => c.page.id)]),
    [
      ['a', ['inner']],
      ['db', []],
    ],
  );
  // The rows did not become roots either.
  assert.equal(
    visibleRows(tree, new Set(['a', 'db', 'inner'])).some((n) => n.page.id.startsWith('row')),
    false,
  );
});

test('a page never moves into a database: its subpages are rows, not pages', () => {
  // `db` is right above `b`, so indenting `b` would put it under the database.
  const pages = [
    page('a', undefined, 1),
    { ...page('db', undefined, 2), kind: 'database' as const },
    page('b', undefined, 3),
  ];

  assert.equal(moveTarget(pages, 'b', 'indent'), undefined);
  assert.equal(dropTarget(pages, 'b', 'db', 'inside'), undefined);
  // Beside it is fine.
  assert.deepEqual(dropTarget(pages, 'b', 'db', 'before'), { parentId: undefined, beforeId: 'db' });
  assert.deepEqual(moveTarget(pages, 'db', 'indent'), { parentId: 'a', beforeId: undefined });
});
