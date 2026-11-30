import assert from 'node:assert/strict';
import { test } from 'node:test';

import { buildOutline } from './outline.ts';

function heading(id: string, level: number, content: unknown, children: unknown[] = []) {
  return { id, type: 'heading', props: { level }, content, children };
}

test('collects h1–h3 in order and joins styled text runs', () => {
  const outline = buildOutline([
    heading('1', 1, [
      { type: 'text', text: 'Install ', styles: {} },
      { type: 'text', text: 'Rust', styles: { bold: true } },
    ]),
    { id: 'p', type: 'paragraph', content: [{ type: 'text', text: 'body', styles: {} }], children: [] },
    heading('2', 2, [{ type: 'link', href: 'https://x', content: [{ type: 'text', text: 'Docs', styles: {} }] }]),
    heading('3', 3, 'plain'),
    heading('4', 4, [{ type: 'text', text: 'too deep', styles: {} }]),
  ]);

  assert.deepEqual(outline, [
    { id: '1', level: 1, text: 'Install Rust' },
    { id: '2', level: 2, text: 'Docs' },
    { id: '3', level: 3, text: 'plain' },
  ]);
});

test('finds headings nested in children', () => {
  const outline = buildOutline([
    {
      id: 'cols',
      type: 'columnList',
      children: [
        { id: 'col', type: 'column', children: [heading('in-col', 2, [{ type: 'text', text: 'Left', styles: {} }])] },
      ],
    },
    heading(
      'toggle',
      1,
      [{ type: 'text', text: 'Toggle', styles: {} }],
      [heading('inside', 3, [{ type: 'text', text: 'Inside', styles: {} }])],
    ),
  ]);

  assert.deepEqual(
    outline.map((o) => o.id),
    ['in-col', 'toggle', 'inside'],
  );
});

test('ignores headings with empty text and tolerates non-block values', () => {
  const outline = buildOutline([
    undefined,
    'text',
    42,
    { type: 'heading' },
    heading('empty', 1, []),
    heading('blank', 1, [{ type: 'text', text: '   ', styles: {} }]),
    heading('ok', 1, [{ type: 'text', text: ' Real ', styles: {} }]),
  ]);

  assert.deepEqual(outline, [{ id: 'ok', level: 1, text: 'Real' }]);
});
