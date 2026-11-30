import assert from 'node:assert/strict';
import { test } from 'node:test';

import { TAG_COLORS, tagStyle } from './tagColors.ts';

test('every tag color maps to its two CSS variables, and an unknown color falls back to gray', () => {
  assert.deepEqual(TAG_COLORS, ['gray', 'brown', 'orange', 'yellow', 'green', 'blue', 'purple', 'pink', 'red']);

  for (const color of TAG_COLORS) {
    assert.deepEqual(tagStyle(color), {
      backgroundColor: `var(--tag-${color}-bg)`,
      color: `var(--tag-${color}-fg)`,
    });
  }

  assert.deepEqual(tagStyle('url(javascript:1)'), tagStyle('gray'));
});
