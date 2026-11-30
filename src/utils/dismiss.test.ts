import assert from 'node:assert/strict';
import { test } from 'node:test';

import { leavesPopover } from './dismiss.ts';

/** A minimal stand-in for DOM nodes: `contains` walks `parent` links. */
interface FakeNode {
  name: string;
  parent?: FakeNode;
  contains: (other: FakeNode) => boolean;
}

function node(name: string, parent?: FakeNode): FakeNode {
  const self: FakeNode = {
    name,
    parent,
    contains: (other) => {
      for (let at: FakeNode | undefined = other; at; at = at.parent) {
        if (at === self) {
          return true;
        }
      }

      return false;
    },
  };

  return self;
}

// A tree row holds both the menu button and the menu; a sibling row sits beside it.
const body = node('body');
const row = node('row', body);
const button = node('button', row);
const menu = node('menu', row);
const item = node('item', menu);
const otherRow = node('other row', body);

test('a press or focus inside the popover or its button does not close it', () => {
  for (const kind of ['press', 'focus'] as const) {
    assert.equal(leavesPopover(item, [menu, button], kind), false);
    assert.equal(leavesPopover(button, [menu, button], kind), false);
  }
});

test('focus moving to an element around the popover does not close it', () => {
  // WebKit does not focus a clicked button: focus goes to the nearest focusable ancestor.
  assert.equal(leavesPopover(row, [menu, button], 'focus'), false);
  assert.equal(leavesPopover(body, [menu, button], 'focus'), false);
});

test('a press on the element around it, or anything else, closes it', () => {
  assert.equal(leavesPopover(row, [menu, button], 'press'), true);
  assert.equal(leavesPopover(otherRow, [menu, button], 'press'), true);
  assert.equal(leavesPopover(otherRow, [menu, button], 'focus'), true);
  assert.equal(leavesPopover(undefined, [menu, button], 'press'), false);
});
