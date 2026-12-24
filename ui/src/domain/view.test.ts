import assert from 'node:assert/strict';
import { test } from 'node:test';
import { extensionOf, modesOf, viewerOf, viewUrl } from './view.ts';

test('見せ方は、拡張子で決まる', () => {
  assert.deepEqual(['a/b.PNG', 'x.test.md', 'dir.png/raw', '.svg', 'Makefile', 'a.rs'].map(viewerOf), ['image', 'markdown', null, null, null, null]);
  assert.deepEqual(['.env', 'a.tar.gz', '日本語.csv'].map(extensionOf), ['', 'gz', 'csv']);
});

test('文字のファイルなら、元の文字にも切り替えられる', () => {
  assert.deepEqual(modesOf('image', true), ['view', 'source']);
  assert.deepEqual(modesOf('image', false), ['view']);
  assert.deepEqual(modesOf('pdf', false), ['view']);
  assert.deepEqual(modesOf(null, true), ['source']);
  // 中身が文字だった動画の名前のファイルは、文字として直せるほうがよい
  assert.deepEqual(modesOf('media', true), ['source']);
});

test('URL では、名前の記号を逃がす', () => {
  assert.equal(viewUrl(3, 'docs/図 #1?.png', 'ab'), 'work://3/docs/%E5%9B%B3%20%231%3F.png?v=ab');
  assert.equal(viewUrl(3, '/tmp/a.png', ''), 'work://3//tmp/a.png?v=');
});
