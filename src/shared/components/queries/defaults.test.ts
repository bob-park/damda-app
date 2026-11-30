import assert from 'node:assert/strict';
import { test } from 'node:test';

import { QUERY_DEFAULTS } from './defaults.ts';

test('commands run even when the Mac is offline: they never leave the machine', () => {
  assert.equal(QUERY_DEFAULTS.queries.networkMode, 'always');
  assert.equal(QUERY_DEFAULTS.mutations.networkMode, 'always');
});
