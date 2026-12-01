import assert from 'node:assert/strict';
import { test } from 'node:test';

import { findMatches, startIndex } from './findMatches.ts';

test('finds every occurrence, ignoring case', () => {
  assert.deepEqual(findMatches('Deploy, then deploy again', 'DEPLOY'), [
    { from: 0, to: 6 },
    { from: 13, to: 19 },
  ]);
});

test('finds Korean text', () => {
  assert.deepEqual(findMatches('다음 배포 전에 배포', '배포'), [
    { from: 3, to: 5 },
    { from: 9, to: 11 },
  ]);
});

test('an empty query matches nothing', () => {
  assert.deepEqual(findMatches('abc', ''), []);
});

test('matches do not overlap', () => {
  assert.deepEqual(findMatches('aaaa', 'aa'), [
    { from: 0, to: 2 },
    { from: 2, to: 4 },
  ]);
});

test('regex characters in the query are literal', () => {
  assert.deepEqual(findMatches('a.b axb (c)', '.'), [{ from: 1, to: 2 }]);
  assert.deepEqual(findMatches('a.b axb (c)', '(c)'), [{ from: 8, to: 11 }]);
});

test('offsets index the original text when lowercasing changes its length', () => {
  assert.deepEqual(findMatches('İ x', 'x'), [{ from: 2, to: 3 }]);
});

test('starts at the first match at or after a position, else at the first', () => {
  const matches = [
    { from: 2, to: 4 },
    { from: 10, to: 12 },
    { from: 20, to: 22 },
  ];

  assert.equal(startIndex(matches, 0), 0);
  assert.equal(startIndex(matches, 10), 1);
  assert.equal(startIndex(matches, 11), 2);
  assert.equal(startIndex(matches, 30), 0);
  assert.equal(startIndex([], 5), -1);
});
