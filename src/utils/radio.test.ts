import assert from 'node:assert/strict';
import { test } from 'node:test';

import { arrowStep } from './radio.ts';

test('arrows step with wrap-around, Home and End jump, other keys are ignored', () => {
  assert.equal(arrowStep('ArrowRight', 2, 3), 0);
  assert.equal(arrowStep('ArrowDown', 0, 3), 1);
  assert.equal(arrowStep('ArrowLeft', 0, 3), 2);
  assert.equal(arrowStep('ArrowUp', 2, 3), 1);
  assert.equal(arrowStep('Home', 2, 3), 0);
  assert.equal(arrowStep('End', 0, 3), 2);
  assert.equal(arrowStep('a', 0, 3), undefined);
});
