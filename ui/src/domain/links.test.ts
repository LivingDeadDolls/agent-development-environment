import assert from 'node:assert/strict';
import { test } from 'node:test';
import { findPaths, findUrls, longest } from './links.ts';

const urls = (text: string) => findUrls(text).map(({ target }) => target);
/** `files` だけがあるとして、残るリンクの文字と、開く相手と、行と桁 */
const paths = (text: string, ...files: string[]) =>
  longest(findPaths(text).filter(({ target }) => files.includes(target)))
    .toSorted((a, b) => a.start - b.start)
    .map(({ start, end, target, at }) => [text.slice(start, end), target, ...at]);

test('URL の終わりを見分ける', () => {
  assert.deepEqual(urls('see https://a.example/x?q=1#y.'), ['https://a.example/x?q=1#y']);
  assert.deepEqual(urls('(http://a.example/b_(c)) [x](https://b.example/), 「https://c.example/」を開く'), ['http://a.example/b_(c)', 'https://b.example/', 'https://c.example/']);
  assert.deepEqual(urls('http://localhost:5173を開いてください https://ja.example/wiki/東京'), ['http://localhost:5173', 'https://ja.example/wiki/東京']);
  assert.deepEqual(urls('{https://a.example/x} https://b.example/%7D'), ['https://a.example/x', 'https://b.example/%7D']);
  assert.deepEqual(urls('ftp://a.example file.rs'), []);
});

test('かっこや日本語の中のパスを見つける', () => {
  assert.deepEqual(paths('edit(src/a.ts), "~/b c" と ./x/y。', 'src/a.ts', '~/b c', './x/y'), [
    ['src/a.ts', 'src/a.ts'],
    ['~/b c', '~/b c'],
    ['./x/y', './x/y'],
  ]);
  assert.deepEqual(paths('src/a.rsを直す。詳しくはdocs/設計.mdに', 'src/a.rs', 'docs/設計.md'), [
    ['src/a.rs', 'src/a.rs'],
    ['docs/設計.md', 'docs/設計.md'],
  ]);
  assert.deepEqual(paths('app/(group)/[id]/page.tsx:4', 'app/(group)/[id]/page.tsx'), [['app/(group)/[id]/page.tsx:4', 'app/(group)/[id]/page.tsx', 4]]);
  assert.deepEqual(paths('+++ b/src/a.rs', 'src/a.rs'), [['src/a.rs', 'src/a.rs']]);
  assert.deepEqual(paths('+++ b/src/a.rs', 'src/a.rs', 'b/src/a.rs'), [['b/src/a.rs', 'b/src/a.rs']]);
  for (const text of ['src/a.rs*', '**src/a.rs**', '$src/a.rs?', '\\src/a.rs!', '&src/a.rs^', 'src/a.rs...', '[src/a.rs](x)', '（src/a.rs）']) assert.deepEqual(paths(text, 'src/a.rs'), [['src/a.rs', 'src/a.rs']], text);
  // 名前に入っている記号
  for (const name of ['src/$types.d.ts', 'src/a&b.c', 'C#/a.cs', 'a(1).txt', 'src/[...slug].ts']) assert.deepEqual(paths(`error: ${name}:3`, name), [[`${name}:3`, name, 3]], name);
  assert.deepEqual(paths('README.md, a.b --out=x/y.js,x/z.js', 'README.md', 'x/y.js', 'x/z.js'), [
    ['README.md', 'README.md'],
    ['x/y.js', 'x/y.js'],
    ['x/z.js', 'x/z.js'],
  ]);
});

test('いろいろな書き方の行番号と桁を読む', () => {
  for (const [text, link, ...at] of [
    ['error at src/a.rs:12:3', 'src/a.rs:12:3', 12, 3],
    ['src/a.rs:12: x', 'src/a.rs:12', 12],
    ['src/a.rs:12:use std::io;', 'src/a.rs:12', 12],
    ['src/a.rs:12:3:error', 'src/a.rs:12:3', 12, 3],
    ['(src/a.rs:12-20)', 'src/a.rs:12-20', 12],
    ['src/a.rs(12,3): error', 'src/a.rs(12,3)', 12, 3],
    ['src/a.rs(12): error', 'src/a.rs(12)', 12],
    ['@src/a.rs#L12-L20', 'src/a.rs#L12-L20', 12],
    ['  File "src/a.rs", line 12, in f', 'src/a.rs", line 12', 12],
    ['src/a.rs: line 12: x: command not found', 'src/a.rs: line 12', 12],
    ['in src/a.rs on line 12', 'src/a.rs on line 12', 12],
  ] as const)
    assert.deepEqual(paths(text, 'src/a.rs'), [[link, 'src/a.rs', ...at]], text);
});

test('時刻や日付は、行番号とみなさない', () => {
  for (const text of ['a.log 12:30', 'a.log:12:30:45 start', 'a.log:2026-12-25 start', 'a.log:1234567890']) assert.deepEqual(paths(text, 'a.log'), [['a.log', 'a.log']], text);
  assert.deepEqual(paths('a.log:120:12:30:45 start', 'a.log'), [['a.log:120:12', 'a.log', 120, 12]]);
  // 名前に入っている
  assert.deepEqual(paths('log/12:30 を見る', 'log/12', 'log/12:30'), [['log/12:30', 'log/12:30']]);
  assert.deepEqual(findPaths('12:30 10:00-11:00'), []);
});

test('空白の入ったパスを、長いほうから選ぶ', () => {
  const spaced = '/w/日本語 フォルダ/a b.md';
  assert.deepEqual(paths(`error: ${spaced}:3:1 - x`, spaced, '/w'), [[`${spaced}:3:1`, spaced, 3, 1]]);
  assert.deepEqual(paths('-rw-r--r--  1 u  staff  0 12 25 12:30 my file.txt', 'my file.txt'), [['my file.txt', 'my file.txt']]);
  assert.deepEqual(paths('a.txt  b.txt', 'a.txt', 'b.txt'), [
    ['a.txt', 'a.txt'],
    ['b.txt', 'b.txt'],
  ]);
});

test('URL の中と、ただの記号や数は、パスとして調べない', () => {
  assert.deepEqual(findPaths('https://a.example/src/a.rs ... / ~ // -- ok'), []);
  const text = 'https://a.example/src/a.rs  src/a.rs';
  assert.deepEqual(findPaths(text, text.indexOf('src'), text.length, findUrls(text)), [{ start: text.lastIndexOf('src'), end: text.length, target: 'src/a.rs', at: [] }]);
});

test('進捗の点や整数の並びは、折り返してもパスにならない', () => {
  assert.deepEqual(findPaths('.'.repeat(12800), 6400, 6720), []);
  assert.deepEqual(findPaths('src/a.rs ' + '.'.repeat(12800), 6400, 6720), []);
  assert.deepEqual(findPaths('[12,43,22],'.repeat(100), 480, 600), []);
});

test('見ている範囲の外に区切りや拡張子があってもパスを見つける', () => {
  const path = '/' + 'あ'.repeat(399);
  assert.deepEqual(findPaths(path + ':3', 400, 402), [{ start: 0, end: 402, target: path, at: [3] }]);
  const file = 'a'.repeat(398) + '.0';
  assert.deepEqual(findPaths(file, 0, 1), [{ start: 0, end: 400, target: file, at: [] }]);
  assert.deepEqual(findPaths('a._:3', 0, 1), [
    { start: 0, end: 3, target: 'a._', at: [] },
    { start: 0, end: 5, target: 'a._', at: [3] },
  ]);
});

test('長い行では、見ている所に掛かるものだけを、限りのある数だけ調べる', () => {
  assert.deepEqual([...new Set(findPaths('src/a.rs  src/b.rs', 10, 18).map(({ target }) => target))], ['src/b.rs']);
  const many = findPaths('a/b,'.repeat(1000));
  assert.ok(many.some(({ start, target }) => start === 0 && target === 'a/b'));
  assert.ok(many.length < 1500 && many.every(({ target }) => target.length <= 400));
});
