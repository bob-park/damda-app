import assert from 'node:assert/strict';
import { test } from 'node:test';

import { linkTarget, pageLink, parsePageLink } from './pageLink.ts';

const ID = '0b6f1a52-3c4d-4e5f-8a9b-0c1d2e3f4a5b';

test('round-trips a page link', () => {
  assert.equal(pageLink(ID), `damda://page/${ID}`);
  assert.equal(parsePageLink(pageLink(ID)), ID);
  assert.deepEqual(linkTarget(pageLink(ID)), { kind: 'page', id: ID });
});

test('http, https and mailto are external', () => {
  for (const url of ['http://example.com/a?b=1', 'https://example.com', 'HTTPS://EXAMPLE.COM/x', 'mailto:a@b.co']) {
    assert.deepEqual(linkTarget(url), { kind: 'external', url }, url);
  }
});

test('file:, javascript:, data: and unknown schemes are blocked', () => {
  for (const url of [
    'file:///etc/passwd',
    'javascript:alert(1)',
    ' javascript:alert(1)',
    'data:text/html,<script>',
    'vbscript:x',
    'x-apple-reminder://1',
    'tauri://localhost/index.html',
    '/relative/path',
    '',
    'not a url',
  ]) {
    assert.deepEqual(linkTarget(url), { kind: 'blocked' }, url);
  }
});

test('a damda:// link with a bad id is blocked', () => {
  for (const url of ['damda://page/../x', 'damda://page/123', 'damda://other/' + ID, `damda://page/${ID}/extra`]) {
    assert.equal(parsePageLink(url), undefined, url);
    assert.deepEqual(linkTarget(url), { kind: 'blocked' }, url);
  }
});
