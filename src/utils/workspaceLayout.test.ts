import assert from 'node:assert/strict';
import { test } from 'node:test';

import {
  EMPTY_LAYOUT,
  OUTLINE_WIDTH,
  SIDEBAR_WIDTH,
  clampSidebarWidth,
  clampWidth,
  layoutFor,
  parseSaved,
  pickWorkspace,
} from './workspaceLayout.ts';

test('parses the per-workspace shape', () => {
  const saved = parseSaved(
    JSON.stringify({
      workspaceId: 'w1',
      layouts: { w1: { tabs: ['a', 'b'], activeTabId: 'b', expandedIds: ['a'] } },
      sidebarCollapsed: true,
      outlineCollapsed: false,
    }),
  );

  assert.equal(saved.workspaceId, 'w1');
  assert.deepEqual(saved.layouts.w1, { tabs: ['a', 'b'], activeTabId: 'b', expandedIds: ['a'] });
  assert.equal(saved.sidebarCollapsed, true);
  assert.equal(saved.legacy, undefined);
});

test('keeps a single-workspace layout from before workspaces as legacy, for the first workspace shown', () => {
  const saved = parseSaved(
    JSON.stringify({
      tabs: ['a'],
      activeTabId: 'a',
      expandedIds: ['x'],
      sidebarCollapsed: false,
      outlineCollapsed: true,
    }),
  );

  assert.deepEqual(saved.legacy, { tabs: ['a'], activeTabId: 'a', expandedIds: ['x'] });
  assert.equal(saved.outlineCollapsed, true);
  assert.deepEqual(layoutFor(saved, 'w1'), { tabs: ['a'], activeTabId: 'a', expandedIds: ['x'] });
});

test('layoutFor prefers the stored layout and falls back to an empty one', () => {
  const saved = parseSaved(JSON.stringify({ layouts: { w1: { tabs: ['a'], expandedIds: [] } } }));

  assert.deepEqual(layoutFor(saved, 'w1'), { tabs: ['a'], activeTabId: 'a', expandedIds: [] });
  assert.deepEqual(layoutFor(saved, 'w2'), EMPTY_LAYOUT);
});

test('tolerates garbage and missing storage', () => {
  for (const raw of [undefined, '', 'not json', '[]', '42', JSON.stringify({ layouts: 'x', tabs: [1, 2] })]) {
    const saved = parseSaved(raw);

    assert.deepEqual(saved.layouts, {});
    assert.equal(saved.sidebarCollapsed, false);
    assert.deepEqual(layoutFor(saved, 'w'), EMPTY_LAYOUT);
  }
});

test('an active tab that is not among the tabs falls back to the first tab', () => {
  const saved = parseSaved(
    JSON.stringify({ layouts: { w: { tabs: ['a', 'b'], activeTabId: 'zzz', expandedIds: [] } } }),
  );

  assert.equal(layoutFor(saved, 'w').activeTabId, 'a');
});

test('pickWorkspace keeps a saved id that exists and falls back to the first', () => {
  assert.equal(pickWorkspace('w2', ['w1', 'w2']), 'w2');
  assert.equal(pickWorkspace('gone', ['w1', 'w2']), 'w1');
  assert.equal(pickWorkspace(undefined, ['w1']), 'w1');
  assert.equal(pickWorkspace('w1', []), undefined);
});

test('the sidebar width is remembered, kept within bounds, and defaults when unreadable', () => {
  assert.equal(parseSaved(JSON.stringify({ layouts: {}, sidebarWidth: 300 })).sidebarWidth, 300);
  assert.equal(parseSaved(JSON.stringify({ layouts: {}, sidebarWidth: 5000 })).sidebarWidth, SIDEBAR_WIDTH.max);
  assert.equal(parseSaved(JSON.stringify({ layouts: {}, sidebarWidth: 'wide' })).sidebarWidth, SIDEBAR_WIDTH.default);
  assert.equal(parseSaved(undefined).sidebarWidth, SIDEBAR_WIDTH.default);
  assert.equal(clampSidebarWidth(SIDEBAR_WIDTH.min - 50), SIDEBAR_WIDTH.min);
  assert.equal(clampSidebarWidth(250.6), 251);
});

test('the outline width is remembered and kept within its own bounds', () => {
  assert.equal(parseSaved(JSON.stringify({ layouts: {}, outlineWidth: 260 })).outlineWidth, 260);
  assert.equal(parseSaved(JSON.stringify({ layouts: {}, outlineWidth: 2 })).outlineWidth, OUTLINE_WIDTH.min);
  assert.equal(parseSaved(undefined).outlineWidth, OUTLINE_WIDTH.default);
  assert.equal(clampWidth(9999, OUTLINE_WIDTH), OUTLINE_WIDTH.max);
});
