import assert from 'node:assert/strict';
import { test } from 'node:test';
import { pieces, resultRows, splitPlace, type Hit } from './find.ts';

test('名前の後ろの行と桁を分ける。打っている途中の : は、まだ名前に含めない', () => {
  const split = (query: string) => Object.values(splitPlace(query));
  assert.deepEqual(split('src/a.rs:12:3'), ['src/a.rs', 12, 3]);
  assert.deepEqual(split('a.rs:12:'), ['a.rs', 12, 0]);
  assert.deepEqual(split('a.rs:'), ['a.rs', 0, 0]);
  assert.deepEqual(split('a.rs'), ['a.rs', 0, 0]);
  assert.deepEqual(split(':12'), ['', 12, 0]);
  assert.deepEqual(split('a:b.txt'), ['a:b.txt', 0, 0]);
  assert.deepEqual(split(''), ['', 0, 0]);
});

test('合った所で分ける', () => {
  const shown = (...args: Parameters<typeof pieces>) => pieces(...args).map(({ text, hit }) => (hit ? `[${text}]` : text));
  assert.deepEqual(shown('FilePane.svelte', [[0, 2], [4, 6]]), ['[Fi]', 'le', '[Pa]', 'ne.svelte']);
  assert.deepEqual(shown('abc', []), ['abc']);
  // パスの src/ の分だけずらす。フォルダの中の印は、名前には付かない
  assert.deepEqual(shown('a.ts', [[0, 3], [4, 5]], 4), ['[a]', '.ts']);
  assert.deepEqual(shown('src', [[1, 3], [4, 5]]), ['s', '[rc]']);
});

test('結果は、名前が合ったファイルの後に、ファイルごとに並び、閉じたものの中は出ない', () => {
  const hit = (line: number): Hit => ({ line, column: 1, text: '', marks: [] });
  const files = [{ path: 'a', hits: [hit(1), hit(9)] }, { path: 'b', hits: [hit(2)] }];
  const shown = (closed: string[]) => resultRows(['x.md'], files, new Set(closed)).map((row) => `${row.kind} ${row.kind === 'hit' ? row.hit.line : row.path}`);
  assert.deepEqual(shown([]), ['names ', 'name x.md', 'file a', 'hit 1', 'hit 9', 'file b', 'hit 2']);
  assert.deepEqual(shown(['', 'a']), ['names ', 'file a', 'file b', 'hit 2']);
  assert.deepEqual(resultRows([], [], new Set()), []);
});
