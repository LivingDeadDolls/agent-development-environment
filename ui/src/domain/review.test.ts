import assert from 'node:assert/strict';
import test from 'node:test';
import { changesIn, diffRows, type Patch } from './patch.ts';
import { hitsIn, picked, pickedIn, piecesOf, withConflicts, withNotes, type Note, type Places, type ShownRow } from './review.ts';

const patch: Patch = {
  hunks: [
    { old: 2, new: 2, title: '', lines: [' b', '-c', '-d', '+C', ' e'] },
    { old: 9, new: 8, title: '', lines: [' h', '+i', ' j'] },
  ],
  binary: false,
  cut: false,
  modes: null,
  version: '1',
};
const note = (id: number, old: boolean, from: number, to = from): Note => ({ id, path: 'a', old, from, to, quote: '', before: [], after: [], text: '', sent: null });
/** 隠れている行は …、メモは番号、書く欄は _ */
const shown = (rows: ShownRow[]) => rows.map((row) => (row.type === 'gap' ? '…' : row.type === 'note' ? row.note.id : row.type === 'write' ? '_' : row.type === 'line' ? row.line.text : `${row.pair.left?.text ?? ''}|${row.pair.right?.text ?? ''}`));

test('選んだ行は、片方の側だけを、隠れている行の手前まで取る', () => {
  const rows = diffRows(patch, false);
  assert.deepEqual(shown(rows), ['…', 'b', 'c', 'd', 'C', 'e', '…', 'h', 'i', 'j']);
  assert.deepEqual(pickedIn(rows, 1, 4, false), { old: false, from: 2, to: 3, quote: 'b\nC', before: [], after: ['e'] });
  assert.deepEqual(pickedIn(rows, 4, 1, false), { old: false, from: 2, to: 3, quote: 'b\nC', before: [], after: ['e'] }, '下から上へ');
  assert.deepEqual(pickedIn(rows, 2, 3, true), { old: true, from: 3, to: 4, quote: 'c\nd', before: ['b'], after: ['e'] });
  assert.deepEqual(pickedIn(rows, 5, 9, false), { old: false, from: 4, to: 4, quote: 'e', before: ['b', 'C'], after: [] });
  assert.equal(pickedIn(rows, 2, 3, false), null, '後の側には無い');
  const beside = diffRows(patch, true);
  assert.deepEqual(shown(beside), ['…', 'b|b', 'c|C', 'd|', 'e|e', '…', 'h|h', '|i', 'j|j']);
  assert.deepEqual(pickedIn(beside, 2, 4, true), { old: true, from: 3, to: 5, quote: 'c\nd\ne', before: ['b'], after: [] });
});

test('メモは、付いている行の下に出て、行を直しても書いている途中のものは消えない', () => {
  const rows = diffRows(patch, false);
  const notes = [note(1, true, 4), note(2, false, 9), note(3, false, 99), note(4, false, 9)];
  const places: Places = { 1: [4, 4], 2: [9, 9], 3: null };
  const all = withNotes(rows, notes, places, null);
  assert.deepEqual(shown(all), ['…', 'b', 'c', 'd', 1, 'C', 'e', '…', 'h', 'i', 2, 4, 'j'], '行が見つからないものは、出さない。まだ聞いていないものは、付けた行に出す');
  assert.deepEqual(changesIn(all), [2, 9], 'メモで分かれても、1 つの変更箇所');
  const writing = { old: false, from: 9, to: 9, quote: '', before: [], after: [], note: 2 };
  assert.deepEqual(shown(withNotes(rows, notes, places, writing)).slice(8), ['h', 'i', 4, '_', 'j']);
  assert.deepEqual(shown(withNotes(rows, [], {}, { ...writing, to: 50 })).slice(0, 2), ['_', '…']);
  assert.equal(withNotes(rows, [], {}, null), rows);
});

test('ぶつかった所の始まりの行の上に、選ぶ欄が入る', () => {
  for (const split of [false, true]) {
    const rows = diffRows(patch, split);
    const conflict = { line: rows.flatMap((row) => (row.type === 'line' ? [row.line] : row.type === 'pair' ? [row.pair.right] : [])).find((line) => line?.kind === 'add')!.new!, base: null, mark: '1' };
    const shown = withConflicts(rows, [conflict]);
    const at = shown.findIndex(({ type }) => type === 'conflict');
    assert.deepEqual([shown.length, shown.toSpliced(at, 1)], [rows.length + 1, rows]);
    const next = shown[at + 1]!;
    assert.equal(next.type === 'line' ? next.line.new : next.type === 'pair' && next.pair.right?.new, conflict.line);
  }
  const rows = diffRows(patch, false);
  assert.equal(withConflicts(rows, []), rows);
});

test('探している文字は、大文字と小文字を区別せず、違う所と重なっていても分かる', () => {
  const shape = (text: string, part: [number, number] | null, word: string) => piecesOf(text, part, word).map(({ text, changed, hit }) => `${changed ? '*' : ''}${hit ? '!' : ''}${text}`);
  assert.deepEqual(shape('let User = user;', null, 'user'), ['let ', '!User', ' = ', '!user', ';']);
  assert.deepEqual(shape('abcdef', [1, 4], 'cd'), ['a', '*b', '*!cd', 'ef']);
  assert.deepEqual(shape('abc', null, 'x'), ['abc']);
  assert.deepEqual(shape('', null, 'x'), []);
  const named = piecesOf('let a = 1;', [4, 5], 'le', [[0, 3, 'k'], [8, 9, 'n'], [9, 20, 'x']]).map(({ text, name, hit, changed }) => `${text}${name ?? ''}${hit ? '!' : ''}${changed ? '*' : ''}`);
  assert.deepEqual(named, ['lek!', 'tk', ' ', 'a*', ' = ', '1n', ';x']);
  const long = `${'"a",'.repeat(1000)}`;
  assert.deepEqual(piecesOf(long, [0, 3], 'a', [[0, 3, 's']]).map(({ text, changed, hit, name }) => [text.length, changed, hit, name]), [[3, true, false, null], [long.length - 3, false, false, null]], '長い行は、細かく分けない');
  assert.deepEqual(hitsIn(diffRows(patch, false), 'c'), [2, 4]);
  assert.deepEqual(hitsIn(diffRows(patch, true), 'c'), [2], '左右のどちらにもあれば、1 行');
  assert.deepEqual(hitsIn(diffRows(patch, false), ''), []);
});

test('ファイルの行に付けるメモは、前と後の行も覚える', () => {
  const text = 'a\nb\nc\nd\ne\nf\n';
  assert.deepEqual(picked(text, 2, 3), { old: false, from: 2, to: 3, quote: 'b\nc', before: ['a'], after: ['d', 'e', 'f'] });
  assert.deepEqual(picked(text, 6, 6), { old: false, from: 6, to: 6, quote: 'f', before: ['c', 'd', 'e'], after: [''] });
});
