import assert from 'node:assert/strict';
import { test } from 'node:test';
import { diffLines } from './diff.ts';

const MARKS = { same: ' ', add: '+', remove: '-', gap: '…' };
const shown = (before: string | null, after: string) => diffLines(before, after).map(({ kind, text }) => MARKS[kind] + text);
const numbered = (count: number) => Array.from({ length: count }, (_, i) => `${i + 1}`);

test('変わった行だけに印が付く', () => {
  assert.deepEqual(shown('a\nb\nc\nd\n', 'a\nx\nc\nd\ne\n'), [' a', '-b', '+x', ' c', ' d', '+e']);
  assert.deepEqual(shown(null, 'a\nb\n'), ['+a', '+b']);
  assert.deepEqual(shown('a\n', ''), ['-a']);
  assert.deepEqual(shown('a', 'a'), []);
});

test('離れた所の変わっていない行は、飛ばす', () => {
  const before = numbered(30);
  const after = before.map((line) => (line === '10' || line === '25' ? 'x' : line));
  assert.deepEqual(shown(before.join('\n'), after.join('\n')), [' 7', ' 8', ' 9', '-10', '+x', ' 11', ' 12', ' 13', '…', ' 22', ' 23', ' 24', '-25', '+x', ' 26', ' 27', ' 28', '…']);
});

test('大きいファイルを丸ごと書き換えても、待たせない', () => {
  const [before, after] = ['a', 'b'].map((mark) => numbered(20_000).map((line) => mark + line).join('\n'));
  const started = performance.now();
  assert.equal(diffLines(before!, after!).length, 40_000);
  assert.ok(performance.now() - started < 2000);
});
