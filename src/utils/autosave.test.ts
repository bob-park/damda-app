import assert from 'node:assert/strict';
import { mock, test } from 'node:test';

import { createAutosave } from './autosave.ts';

test('saves the last scheduled value once, delayMs after the last schedule', () => {
  mock.timers.enable({ apis: ['setTimeout'] });

  const saved: string[] = [];
  const autosave = createAutosave<string>((value) => saved.push(value), 1000);

  autosave.schedule('a');
  mock.timers.tick(900);
  autosave.schedule('ab');
  mock.timers.tick(900);
  assert.deepEqual(saved, []);

  mock.timers.tick(100);
  assert.deepEqual(saved, ['ab']);

  mock.timers.tick(5000);
  assert.deepEqual(saved, ['ab']);
  mock.timers.reset();
});

test('flush saves a pending value now and cancels the timer', () => {
  mock.timers.enable({ apis: ['setTimeout'] });

  const saved: string[] = [];
  const autosave = createAutosave<string>((value) => saved.push(value), 1000);

  autosave.schedule('a');
  autosave.flush();
  assert.deepEqual(saved, ['a']);

  mock.timers.tick(2000);
  assert.deepEqual(saved, ['a']);
  mock.timers.reset();
});

test('flush with nothing pending does not save', () => {
  const saved: string[] = [];
  const autosave = createAutosave<string>((value) => saved.push(value), 1000);

  autosave.flush();
  assert.deepEqual(saved, []);
});

test('a falsy value is still saved', () => {
  const saved: string[] = [];
  const autosave = createAutosave<string>((value) => saved.push(value), 1000);

  autosave.schedule('');
  autosave.flush();
  assert.deepEqual(saved, ['']);
});

test('a failed save keeps the value, and the next flush tries it again', async () => {
  const attempts: string[] = [];
  let fail = true;
  const autosave = createAutosave<string>((value) => {
    attempts.push(value);

    return fail ? Promise.reject(new Error('disk full')) : Promise.resolve();
  }, 1000);

  autosave.schedule('a');
  autosave.flush();
  await new Promise((resolve) => setImmediate(resolve));

  fail = false;
  autosave.flush();
  await new Promise((resolve) => setImmediate(resolve));
  autosave.flush();

  assert.deepEqual(attempts, ['a', 'a']);
});

test('a value scheduled after a failed save replaces the failed one', async () => {
  const attempts: string[] = [];
  const autosave = createAutosave<string>((value) => {
    attempts.push(value);

    return value === 'a' ? Promise.reject(new Error('io')) : Promise.resolve();
  }, 1000);

  autosave.schedule('a');
  autosave.flush();
  autosave.schedule('ab');
  await new Promise((resolve) => setImmediate(resolve));
  autosave.flush();

  assert.deepEqual(attempts, ['a', 'ab']);
});

test('isPending tells whether a value is waiting to be saved', () => {
  mock.timers.enable({ apis: ['setTimeout'] });

  const autosave = createAutosave<string>(() => undefined, 1000);

  assert.equal(autosave.isPending(), false);
  autosave.schedule('a');
  assert.equal(autosave.isPending(), true);
  mock.timers.tick(1000);
  assert.equal(autosave.isPending(), false);

  mock.timers.reset();
});
