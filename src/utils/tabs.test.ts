import assert from 'node:assert/strict';
import { test } from 'node:test';

import { closeTab, openTab, pruneTabs } from './tabs.ts';

test('opening an open page only activates it', () => {
  assert.deepEqual(openTab({ tabs: ['a', 'b'], activeId: 'b' }, 'a', false), { tabs: ['a', 'b'], activeId: 'a' });
  assert.deepEqual(openTab({ tabs: ['a', 'b'], activeId: 'b' }, 'a', true), { tabs: ['a', 'b'], activeId: 'a' });
});

test('opening without newTab replaces the active tab in place', () => {
  assert.deepEqual(openTab({ tabs: ['a', 'b', 'c'], activeId: 'b' }, 'x', false), {
    tabs: ['a', 'x', 'c'],
    activeId: 'x',
  });
});

test('opening with newTab appends', () => {
  assert.deepEqual(openTab({ tabs: ['a', 'b'], activeId: 'a' }, 'x', true), { tabs: ['a', 'b', 'x'], activeId: 'x' });
});

test('opening into an empty state adds the first tab', () => {
  assert.deepEqual(openTab({ tabs: [] }, 'x', false), { tabs: ['x'], activeId: 'x' });
});

test('closing the active middle tab activates the right neighbour', () => {
  assert.deepEqual(closeTab({ tabs: ['a', 'b', 'c'], activeId: 'b' }, 'b'), { tabs: ['a', 'c'], activeId: 'c' });
});

test('closing the active rightmost tab activates the left neighbour', () => {
  assert.deepEqual(closeTab({ tabs: ['a', 'b'], activeId: 'b' }, 'b'), { tabs: ['a'], activeId: 'a' });
});

test('closing an inactive tab keeps the active one', () => {
  assert.deepEqual(closeTab({ tabs: ['a', 'b', 'c'], activeId: 'c' }, 'a'), { tabs: ['b', 'c'], activeId: 'c' });
  assert.deepEqual(closeTab({ tabs: ['a'], activeId: 'a' }, 'zzz'), { tabs: ['a'], activeId: 'a' });
});

test('closing the last tab leaves no active tab', () => {
  assert.deepEqual(closeTab({ tabs: ['a'], activeId: 'a' }, 'a'), { tabs: [], activeId: undefined });
});

test('pruneTabs removes missing pages and keeps a valid active tab', () => {
  assert.deepEqual(pruneTabs({ tabs: ['a', 'b', 'c'], activeId: 'c' }, new Set(['a', 'c'])), {
    tabs: ['a', 'c'],
    activeId: 'c',
  });
  // The active page is gone: its right neighbour takes over, else the left one.
  assert.deepEqual(pruneTabs({ tabs: ['a', 'b', 'c'], activeId: 'b' }, new Set(['a', 'c'])), {
    tabs: ['a', 'c'],
    activeId: 'c',
  });
  assert.deepEqual(pruneTabs({ tabs: ['a', 'b'], activeId: 'b' }, new Set(['a'])), { tabs: ['a'], activeId: 'a' });
  assert.deepEqual(pruneTabs({ tabs: ['a'], activeId: 'a' }, new Set()), { tabs: [], activeId: undefined });
});
