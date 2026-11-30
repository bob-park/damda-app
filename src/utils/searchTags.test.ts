import assert from 'node:assert/strict';
import { test } from 'node:test';

import { matchingTags } from './searchTags.ts';

const tag = (id: string, name: string) => ({ id, name, color: 'gray', position: 0 });
const tags = [tag('1', 'Rust'), tag('2', 'trust fund'), tag('3', 'TypeScript'), tag('4', '러스트')];

test('matchingTags finds tags whose name contains the text, ignoring case and spaces around it', () => {
  assert.deepEqual(
    matchingTags(tags, ' rust ').map((t) => t.id),
    ['1', '2'],
  );
  assert.deepEqual(
    matchingTags(tags, '러스').map((t) => t.id),
    ['4'],
  );
});

test('a name that starts with the text comes first', () => {
  assert.deepEqual(
    matchingTags([tag('a', 'trust'), tag('b', 'Rust')], 'ru').map((t) => t.id),
    ['b', 'a'],
  );
});

test('no text, no tags', () => {
  assert.deepEqual(matchingTags(tags, '  '), []);
});
