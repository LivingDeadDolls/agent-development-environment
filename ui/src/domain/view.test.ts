import assert from 'node:assert/strict';
import { test } from 'node:test';
import { byteSize, extensionOf, longPlace, modesOf, shownAt, viewerOf, viewUrl } from './view.ts';

test('見せ方は、拡張子で決まる', () => {
  assert.deepEqual(['a/b.PNG', 'x.test.md', 'dir.png/raw', '.svg', 'Makefile', 'a.rs'].map((path) => viewerOf(path)), ['image', 'markdown', null, null, null, null]);
  assert.deepEqual(['.env', 'a.tar.gz', '日本語.csv'].map(extensionOf), ['', 'gz', 'csv']);
});

test('文字のファイルなら、元の文字にも切り替えられる', () => {
  assert.deepEqual(modesOf('image', true), ['view', 'both', 'source']);
  assert.deepEqual(modesOf('image', false), ['view']);
  assert.deepEqual(modesOf('pdf', false), ['view']);
  // 中が文字だけでできた PDF もある
  assert.deepEqual(modesOf('pdf', true)[0], 'view');
  assert.deepEqual(modesOf(null, true), ['source']);
  // 中身が文字だった動画の名前のファイルは、文字として直せるほうがよい
  assert.deepEqual(modesOf('media', true), ['source']);
});

test('URL では、名前の記号を逃がす', () => {
  assert.equal(viewUrl(3, 'docs/図 #1?.png', 'ab'), 'work://3/docs/%E5%9B%B3%20%231%3F.png?v=ab');
  assert.equal(viewUrl(3, '/tmp/a.png', ''), 'work://3//tmp/a.png?v=');
});

test('行がとても多いと、描ける高さに縮めて、終わりまで届く', () => {
  const small = longPlace(1000, 18, 360);
  assert.deepEqual([small.height, small.first(180), small.shift(185), small.top(10)], [18000, 10, 180, 180]);
  const [count, row, size] = [5_000_000, 18, 720];
  const long = longPlace(count, row, size);
  assert.ok(long.height < 33_000_000);
  // 終わりまで送ると、最後の行がちょうど見える
  assert.equal(long.first(long.height - size), count - size / row);
  assert.equal(long.shift(1234), 1234);
  // 行を指して送ると、その行が一番上に来る
  for (const line of [0, 1, 777_777, 4_999_000]) assert.ok(Math.abs(long.first(long.top(line)) - line) <= 1, `${line}`);
});

test('大きすぎる文字のファイルは、見える分だけ読む画面にする', () => {
  assert.deepEqual(['a.log', 'a.csv', 'a.md', 'a.png', 'a.html'].map((path) => viewerOf(path, true)), ['long', 'long', 'long', 'image', 'page']);
  assert.deepEqual(['a.zip', 'a.epub', 'a.zip!/b.csv', 'Makefile'].map((path) => viewerOf(path)), ['archive', 'book', 'table', null]);
});

test('大きさを、読める形で書く', () => {
  assert.deepEqual([0, 999, 1024, 1536, 10 * 1024, 5.25 * 1024 ** 2, 3 * 1024 ** 3].map(byteSize), ['0 B', '999 B', '1.0 KB', '1.5 KB', '10 KB', '5.3 MB', '3.0 GB']);
});

test('会話の中の画像は、手元のファイルだけを見せ、外のものは読みに行かない', () => {
  const url = (href: string) => shownAt(1, href)?.url ?? null;
  assert.equal(url('./shots/a%20b.png'), 'work://1/shots/a%20b.png?v=');
  assert.equal(url('/w/web/a.png'), 'work://1//w/web/a.png?v=');
  assert.equal(url('file:///w/web/a.png?x#y'), 'work://1//w/web/a.png?v=');
  assert.equal(url('data:image/png;base64,aGk='), 'data:image/png;base64,aGk=');
  for (const href of ['https://a.example/x.png', '//a.example/x.png', '../secret.png', 'file://host/x.png', 'data:image/svg+xml;base64,aGk=', 'data:text/html,x.png', 'a.txt', 'a.mp4', '%E0%A4%A.png', '~/x.png']) assert.equal(url(href), null, href);
});
