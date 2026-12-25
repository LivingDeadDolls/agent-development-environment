import assert from 'node:assert/strict';
import { test } from 'node:test';
import { addColumn, addRow, applied, parseTable, removeColumn, removeRow, separatorOf, setCell, shownRows, written } from './table.ts';

const texts = (text: string, separator = ',') => parseTable(text, separator).map((row) => row.map((cell) => cell.text));

test('囲んだ中の区切りと改行は、中身になる', () => {
  assert.deepEqual(texts('a,"b,1","c\n""d"""\n1,,\n'), [['a', 'b,1', 'c\n"d"'], ['1', '', '']]);
  assert.deepEqual(texts('a\r\n"b"\r\n'), [['a'], ['b']]);
  assert.deepEqual(texts('a,b'), [['a', 'b']]);
  assert.deepEqual(texts('a,"閉じない\nb,c'), [['a', '閉じない\nb,c']]);
  assert.deepEqual(texts('x\n\ny\n'), [['x'], [''], ['y']]);
  assert.deepEqual(texts(''), []);
  assert.deepEqual(texts('a,'), [['a', '']]);
});

test('範囲は、元の文字のとおりで、直していない所は変わらない', () => {
  const text = 'name, "n"\r\n"a ""b""",2\r\n';
  const rows = parseTable(text, ',');
  for (const cell of rows.flat()) assert.equal(applied(text, [{ from: cell.from, to: cell.to, insert: text.slice(cell.from, cell.to) }]), text);
  assert.equal(applied(text, [setCell(rows, 1, 1, '3', ',')]), 'name, "n"\r\n"a ""b""",3\r\n');
  assert.equal(applied(text, [setCell(rows, 1, 0, 'x,"y"', ',')]), 'name, "n"\r\n"x,""y""",2\r\n');
  // 足りない列
  assert.equal(applied('a,b,c\n1\n', [setCell(parseTable('a,b,c\n1\n', ','), 1, 2, 'z', ',')]), 'a,b,c\n1,,z\n');
  assert.deepEqual(['a', ' a', 'a;b', 'a,b', 'a\nb'].map((value) => written(value, ',')), ['a', '" a"', 'a;b', '"a,b"', '"a\nb"']);
});

test('行と列を、足して消せる', () => {
  const text = 'a,b\n1,2\n3,4';
  const rows = parseTable(text, ',');
  const after = (change: Parameters<typeof applied>[1][number]) => applied(text, [change]);
  assert.equal(after(addRow(text, rows, 1, ',')), 'a,b\n,\n1,2\n3,4');
  assert.equal(after(addRow(text, rows, 3, ',')), 'a,b\n1,2\n3,4\n,\n');
  assert.equal(after(removeRow(text, rows, 1)), 'a,b\n3,4');
  assert.equal(after(removeRow(text, rows, 2)), 'a,b\n1,2');
  assert.equal(applied('a\n1\n', [removeRow('a\n1\n', parseTable('a\n1\n', ','), 1)]), 'a\n');
  assert.equal(applied(text, addColumn(rows, 0, ',')), ',a,b\n,1,2\n,3,4');
  assert.equal(applied(text, addColumn(rows, 2, ',')), 'a,b,\n1,2,\n3,4,');
  assert.equal(applied(text, removeColumn(rows, 0)), 'b\n2\n4');
  assert.equal(applied(text, removeColumn(rows, 1)), 'a\n1\n3');
  assert.equal(applied('a\n1\n', removeColumn(parseTable('a\n1\n', ','), 0)), '\n\n');
});

test('区切りは、1 行目から決める', () => {
  assert.equal(separatorOf('a.csv', 'a;b;"c,d,e,f"\n1,2,3,4,5'), ';');
  assert.equal(separatorOf('a.TSV', 'a,b\tc'), '\t');
  assert.equal(separatorOf('a.csv', 'x\n'), ',');
});

test('並べ替えと絞り込みは、行の番号を返すだけ', () => {
  const rows = parseTable('n,name\n10,b\n9,A\n,c\n2,ab\n', ',');
  assert.deepEqual(shownRows(rows, '', null), [1, 2, 3, 4]);
  assert.deepEqual(shownRows(rows, '', { column: 0, down: false }), [4, 2, 1, 3]);
  assert.deepEqual(shownRows(rows, '', { column: 0, down: true }), [1, 2, 4, 3]);
  assert.deepEqual(shownRows(rows, 'A', null), [2, 4]);
});
