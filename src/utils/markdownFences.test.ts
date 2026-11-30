import assert from 'node:assert/strict';
import { test } from 'node:test';

import { normalizeFenceLanguages } from './markdownFences.ts';

const languages = {
  text: { aliases: ['text', 'txt', 'plain'] },
  shellscript: { aliases: ['bash', 'sh'] },
  yaml: { aliases: ['yml'] },
};

const fix = (markdown: string) => normalizeFenceLanguages(markdown, languages, 'text');

test('rewrites an alias to its language key', () => {
  assert.equal(fix('```bash\nls\n```'), '```shellscript\nls\n```');
  assert.equal(fix('```yml\na: 1\n```'), '```yaml\na: 1\n```');
});

test('keeps a known key and matches case-insensitively', () => {
  assert.equal(fix('```yaml\na: 1\n```'), '```yaml\na: 1\n```');
  assert.equal(fix('```YAML\na: 1\n```'), '```yaml\na: 1\n```');
});

test('an unknown language falls back, and a fence without one is left alone', () => {
  assert.equal(fix('```dockerfile\nFROM x\n```'), '```text\nFROM x\n```');
  assert.equal(fix('```\nplain\n```'), '```\nplain\n```');
});

test('only opening fences change: code that looks like a fence stays as written', () => {
  const markdown = ['~~~bash', '```yml', 'echo hi', '```', '~~~', '', 'text ```sh inline'].join('\n');

  assert.equal(
    fix(markdown),
    ['~~~shellscript', '```yml', 'echo hi', '```', '~~~', '', 'text ```sh inline'].join('\n'),
  );
});

test('handles indented fences, several blocks and extra info after the language', () => {
  const markdown = ['- item', '  ```sh title="x"', '  ls', '  ```', '', '```yml', 'a: 1', '```'].join('\n');

  assert.equal(
    fix(markdown),
    ['- item', '  ```shellscript title="x"', '  ls', '  ```', '', '```yaml', 'a: 1', '```'].join('\n'),
  );
});
