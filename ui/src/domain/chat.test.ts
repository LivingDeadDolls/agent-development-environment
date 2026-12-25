import assert from 'node:assert/strict';
import { test } from 'node:test';
import { costText, countWorks, rowsOf, titleOf, tokensText, unseen, type Detail, type Item } from './chat.ts';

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

test('許可の前に、題と中身に出ていないものを、漏らさず見せる', () => {
  const detail = (input: unknown, content: Detail['content'] = []): Detail => ({ content, log: '', input, output: null });
  const given = { command: 'rm x', description: '消す', dangerouslyDisableSandbox: true };
  assert.deepEqual(unseen(detail(given, [{ type: 'text', text: '消す' }]), 'rm x'), { dangerouslyDisableSandbox: true });
  assert.deepEqual(unseen(detail({ old_string: 'a', new_string: 'b', replace_all: true }, [{ type: 'diff', path: 'x', old: 'a', new: 'b' }]), 'Edit x'), { replace_all: true });
  assert.equal(unseen(detail({ command: 'ls' }), '`ls`'), null);
  assert.equal(unseen(detail(null), 'ls'), null);
  assert.equal(unseen(detail('rm y'), 'ls'), 'rm y');
  // コマンドの中の ` は、消すと別の意味に見える
  assert.deepEqual(['`npm test`', 'echo "`curl x`"', '`a` && `b`'].map(titleOf), ['npm test', 'echo "`curl x`"', '`a` && `b`']);
});

test('会話の長さと費用を、短く書く', () => {
  assert.deepEqual([0, 499, 1600, 142_300, 999_400, 1_000_000, 1_250_000].map(tokensText), ['1K', '1K', '2K', '142K', '999K', '1M', '1.3M']);
  assert.equal(costText({ amount: 1.234, currency: 'USD' }, 'en'), '$1.23');
  assert.equal(costText({ amount: 12.345, currency: 'credits' }, 'en'), '12.35 credits');
});

test('作業の数は、種類ごとに、決まった順で数える', () => {
  assert.deepEqual(countWorks([tool('fetch'), tool('delete'), tool('execute'), tool('edit'), said('thought'), tool('think')]), [
    ['execute', 1],
    ['edit', 2],
    ['search', 1],
    ['other', 1],
  ]);
});
