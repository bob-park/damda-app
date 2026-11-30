import assert from 'node:assert/strict';
import { test } from 'node:test';

import { parseRef, toRef } from './attachmentRef.ts';

const PAGE = '0b6f1a52-3c4d-4e5f-8a9b-0c1d2e3f4a5b';
const FILE = '1b6f1a52-3c4d-4e5f-8a9b-0c1d2e3f4a5b.png';

test('round-trips a reference', () => {
  assert.equal(toRef(PAGE, FILE), `attachment://${PAGE}/${FILE}`);
  assert.deepEqual(parseRef(toRef(PAGE, FILE)), { pageId: PAGE, file: FILE });
});

test('rejects other schemes, traversal and odd names', () => {
  for (const url of [
    `https://example.com/${FILE}`,
    `file:///${PAGE}/${FILE}`,
    `attachment://../${FILE}`,
    `attachment://${PAGE}/../${FILE}`,
    `attachment://${PAGE}/a/b.png`,
    `attachment://${PAGE}/x.png`,
    `attachment://${PAGE}/${FILE}?x=1`,
    `attachment://${PAGE}/`,
    `attachment://${PAGE.toUpperCase()}/${FILE}`,
    '',
  ]) {
    assert.equal(parseRef(url), undefined, url);
  }
});
