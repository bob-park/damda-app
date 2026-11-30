import type { PageMeta } from '@/domain/pages/apis/pages.dto';

import assert from 'node:assert/strict';
import { test } from 'node:test';

import { ancestorIds, buildTree, displayTitle } from './pageTree.ts';

function page(id: string, parentId?: string, position = 1): PageMeta {
  return { id, parentId, title: id, kind: 'page', position, createdAt: 0, updatedAt: 0 };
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
