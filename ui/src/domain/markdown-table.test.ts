import assert from 'node:assert/strict';
import { test } from 'node:test';
import { cellRange, columnAt, formatTable, isRow, isRule, leadOf, nextCell, splitRow } from './markdown-table.ts';

test('行をセルに分ける。\\| は中身の文字', () => {
  assert.deepEqual(splitRow('| a | b \\| c |  |'), ['a', 'b \\| c', '']);
  assert.deepEqual(splitRow('a | b'), ['a', 'b']);
  assert.deepEqual([isRule('|---|:-:|'), isRule('--- | ---'), isRule('| a | - |'), isRule('||')], [true, true, false, false]);
  assert.deepEqual([isRow('a | b'), isRow('a \\| b')], [true, false]);
});

test('桁をそろえて書き直す', () => {
  const rows = ['|a|名前|', '|:-|-:|', '|1|x|', '|長い文字|'].map(splitRow);
  assert.deepEqual(formatTable(rows), [
    '| a        | 名前 |', //
    '| :------- | ---: |',
    '| 1        | x    |',
    '| 長い文字 |      |',
  ]);
  // もう一度そろえても、変わらない
  const again = formatTable(rows);
  assert.deepEqual(formatTable(again.map(splitRow)), again);
});

test('位置からセルを、セルから範囲を決める', () => {
  const line = '| ab |  | c |';
  assert.deepEqual([0, 1, 3, 6, 8, 11].map((at) => columnAt(line, at)), [0, 0, 0, 1, 1, 2]);
  assert.deepEqual([0, 1, 2].map((column) => cellRange(line, column)), [{ from: 2, to: 4 }, { from: 7, to: 7 }, { from: 10, to: 11 }]);
  assert.deepEqual([columnAt('a | b', 4), cellRange('a | b', 1)], [1, { from: 4, to: 5 }]);
});

test('Tab で、見出しの下の行を飛ばして隣へ。最後の次は、新しい行', () => {
  const rows = [['a', 'b'], ['-', '-'], ['1', '2']];
  assert.deepEqual(nextCell(rows, { row: 0, column: 1 }, 1), { row: 2, column: 0, grown: false });
  assert.deepEqual(nextCell(rows, { row: 2, column: 0 }, -1), { row: 0, column: 1, grown: false });
  assert.deepEqual(nextCell(rows, { row: 2, column: 1 }, 1), { row: 3, column: 0, grown: true });
  assert.equal(nextCell(rows, { row: 0, column: 0 }, -1), null);
});

test('表より前の部分（字下げ・引用・箇条書きの印）を、セルと間違えない', () => {
  assert.deepEqual(['| a |', '  | a |', '> | a |', '- | a |', '  1. | a |', 'a | b', '- a | b'].map(leadOf), ['', '  ', '> ', '- ', '  1. ', '', '']);
});
