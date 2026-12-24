import assert from 'node:assert/strict';
import { test } from 'node:test';
import { findPaths, findUrls, longest, targetOf } from './links.ts';

const urls = (text: string) => findUrls(text).map(({ target }) => target);
/** `files` だけがあるとして、残るリンクの文字と、開く相手 */
const paths = (text: string, ...files: string[]) =>
  longest(findPaths(text).filter(({ target }) => files.includes(target)))
    .toSorted((a, b) => a.start - b.start)
    .map(({ start, end, target }) => [text.slice(start, end), target]);

test('URL の終わりを見分ける', () => {
  assert.deepEqual(urls('see https://a.example/x?q=1#y.'), ['https://a.example/x?q=1#y']);
  assert.deepEqual(urls('(http://a.example/b_(c)) [x](https://b.example/), 「https://c.example/」を開く'), ['http://a.example/b_(c)', 'https://b.example/', 'https://c.example/']);
  assert.deepEqual(urls('http://localhost:5173を開いてください https://ja.example/wiki/東京'), ['http://localhost:5173', 'https://ja.example/wiki/東京']);
  assert.deepEqual(urls('ftp://a.example file.rs'), []);
});

test('行番号の付いたパスと、かっこや日本語の中のパスを見つける', () => {
  assert.deepEqual(paths('error at src/a.rs:12:3', 'src/a.rs'), [['src/a.rs:12:3', 'src/a.rs']]);
  assert.deepEqual(paths('src/a.ts(12,3): error', 'src/a.ts'), [['src/a.ts(12,3)', 'src/a.ts']]);
  assert.deepEqual(paths('edit(src/a.ts), "~/b c" と ./x/y。', 'src/a.ts', './x/y'), [
    ['src/a.ts', 'src/a.ts'],
    ['./x/y', './x/y'],
  ]);
  assert.deepEqual(paths('src/a.rsを直す docs/設計.mdも', 'src/a.rs', 'docs/設計.md'), [['src/a.rs', 'src/a.rs']]);
  assert.deepEqual(paths('app/(group)/[id]/page.tsx:4', 'app/(group)/[id]/page.tsx'), [['app/(group)/[id]/page.tsx:4', 'app/(group)/[id]/page.tsx']]);
  assert.deepEqual(paths('README.md, a.b', 'README.md'), [['README.md', 'README.md']]);
});

test('Markdown のリンクの行き先から、行番号を除く', () => {
  assert.deepEqual(
    ['https://a.example/x%20y:80#L3', 'src/a.rs:12:3', 'src/a.rs#L12-L20', '/w/%E3%83%A1%E3%83%A2%201.md', 'file:///w/a%20b.rs#L3', '100%.md', '#使い方'].map(targetOf),
    ['https://a.example/x%20y:80#L3', 'src/a.rs', 'src/a.rs', '/w/メモ 1.md', 'file:///w/a%20b.rs', '100%.md', '#使い方'],
  );
});

test('URL の中と、ただの記号や数は、パスとして調べない', () => {
  assert.deepEqual(findPaths('https://a.example/src/a.rs ... / ~ // -- ok'), []);
});
