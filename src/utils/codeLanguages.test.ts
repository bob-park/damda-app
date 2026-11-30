import assert from 'node:assert/strict';
import { test } from 'node:test';

import { matchLanguages } from './codeLanguages.ts';

const languages = {
  text: { name: 'Plain Text', aliases: ['text', 'txt', 'plain'] },
  javascript: { name: 'JavaScript', aliases: ['javascript', 'js'] },
  java: { name: 'Java', aliases: ['java'] },
  shellscript: { name: 'Shell', aliases: ['shellscript', 'bash', 'sh', 'zsh'] },
  csharp: { name: 'C#', aliases: ['c#', 'csharp', 'cs'] },
};

const keys = (text: string) => matchLanguages(languages, text).map((item) => item.key);

test('no text lists every language in the given order', () => {
  assert.deepEqual(keys('  '), ['text', 'javascript', 'java', 'shellscript', 'csharp']);
});

test('matches the name, the key and the aliases, ignoring case', () => {
  assert.deepEqual(keys('PLAIN'), ['text']);
  assert.deepEqual(keys('bash'), ['shellscript']);
  assert.deepEqual(keys('c#'), ['csharp']);
  assert.deepEqual(keys('nothing-like-this'), []);
});

test('a name that starts with the text comes before one that only contains it', () => {
  assert.deepEqual(keys('java'), ['java', 'javascript']);
  assert.deepEqual(keys('script'), ['javascript', 'shellscript']);
});
