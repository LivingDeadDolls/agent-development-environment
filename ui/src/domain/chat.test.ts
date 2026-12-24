import assert from 'node:assert/strict';
import { test } from 'node:test';
import { countWorks, rowsOf, type Item } from './chat.ts';

const tool = (kind: string): Item => ({ type: 'tool', title: '', kind, progress: 'completed', places: [] });
const said = (type: 'user' | 'agent' | 'thought'): Item => ({ type, text: '' });

test('続けて行った作業は 1 つにまとまり、発言で分かれる', () => {
  const items = [said('user'), said('thought'), tool('read'), tool('execute'), said('agent'), tool('edit'), said('agent')];
  const rows = rowsOf(items.map((item, i) => ({ number: i + 1, item })));
  assert.deepEqual(
    rows.map((row) => ('work' in row ? row.work.map(({ number }) => number) : row.key)),
    [1, [2, 3, 4], 5, [6], 7],
  );
  // 古いやり取りを上に足しても、下のまとまりの番号は変わらない
  assert.deepEqual(rows.map(({ key }) => key), [1, 2, 5, 6, 7]);
});

test('1 つ増えても、変わっていない行は同じものを返す', () => {
  const entries = [said('user'), tool('read'), said('agent'), tool('edit'), tool('read')].map((item, i) => ({ number: i + 1, item }));
  const before = rowsOf(entries.slice(0, 4));
  const after = rowsOf(entries, before);
  assert.deepEqual(after.map((row, i) => row === before[i]), [true, true, true, false]);
  assert.deepEqual(after, rowsOf(entries));
});

test('作業の数は、種類ごとに、決まった順で数える', () => {
  assert.deepEqual(countWorks([tool('fetch'), tool('delete'), tool('execute'), tool('edit'), said('thought'), tool('think')]), [
    ['execute', 1],
    ['edit', 2],
    ['search', 1],
    ['other', 1],
  ]);
});
