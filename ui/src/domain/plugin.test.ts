import assert from 'node:assert/strict';
import { test } from 'node:test';
import { pageUrl } from './plugin.ts';

test('ページの URL は、ファイルの名前に何が入っていても、そのファイルを指す', () => {
  assert.equal(pageUrl('hello', './page/index.html'), 'plugin://hello/page/index.html');
  assert.equal(pageUrl('hello', '日本語 #1?.html'), 'plugin://hello/%E6%97%A5%E6%9C%AC%E8%AA%9E%20%231%3F.html');
});
