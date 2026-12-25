import assert from 'node:assert/strict';
import { test } from 'node:test';
import { headingsOf, leveled, shownItems, type OutlineItem } from './outline.ts';

test('見出しを読む。コードの中と、先頭の設定の中は数えない', () => {
  const text = '---\n# a: 1\n---\n# 題 **太い** [リンク](x)\n```sh\n# コメント\n```\n~~~\n```\n# x\n~~~\n## 小 ##\n#タグ\n';
  assert.deepEqual(headingsOf(text).map(({ name, level, line }) => [name, level, line]), [
    ['題 太い リンク', 1, 4],
    ['小', 2, 12],
  ]);
});

test('関数などは、字下げで入れ子にする', () => {
  const symbol = (name: string, column: number, line: number) => ({ name, column, line, kind: 'function' as const });
  const items = leveled([symbol('A', 1, 1), symbol('a', 5, 2), symbol('b', 5, 3), symbol('B', 1, 4), symbol('c', 9, 5)]);
  assert.deepEqual(items.map(({ name, level }) => `${name}${level}`), ['A1', 'a2', 'b2', 'B1', 'c2']);
});

test('閉じたものの中は出ない', () => {
  const item = (name: string, level: number, line: number): OutlineItem => ({ name, level, line, column: 1, kind: null });
  const items = [item('1', 1, 1), item('1.1', 2, 2), item('1.1.1', 3, 3), item('2', 1, 4)];
  const names = (closed: number[]) => shownItems(items, new Set(closed)).map(({ name, parent }) => (parent ? `${name}+` : name));
  assert.deepEqual(names([]), ['1+', '1.1+', '1.1.1', '2']);
  assert.deepEqual(names([2]), ['1+', '1.1+', '2']);
  assert.deepEqual(names([1]), ['1+', '2']);
});
