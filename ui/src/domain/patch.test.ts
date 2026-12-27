import assert from 'node:assert/strict';
import { test } from 'node:test';
import { changedPart, changeIn, diffData, diffRows, gapsOf, isChanged, linesOf, pairsOf, type DiffRow, type Hunk, type Line, type Opened, type Patch } from './patch.ts';

const hunk = (old: number, now: number, ...lines: string[]): Hunk => ({ old, new: now, title: 'f()', lines });
const shown = (line: Line | null) => (line ? `${line.old ?? ''}|${line.new ?? ''}|${line.kind === 'same' ? ' ' : line.kind === 'add' ? '+' : '-'}${line.text}${line.open ? '⏎' : ''}` : '');

test('行に、両側の番号が付く', () => {
  const lines = linesOf(hunk(3, 4, ' a', '-b', '-c', '+x', ' d', '+y', '\\ No newline at end of file'));
  assert.deepEqual(lines.map(shown), ['3|4| a', '4||-b', '5||-c', '|5|+x', '6|6| d', '|7|+y⏎']);
  assert.deepEqual(pairsOf(lines).map(({ left, right }) => [shown(left), shown(right)]), [
    ['3|4| a', '3|4| a'],
    ['4||-b', '|5|+x'],
    ['5||-c', ''],
    ['6|6| d', '6|6| d'],
    ['', '|7|+y⏎'],
  ]);
});

test('まとまりの間と、ファイルの前後の、隠れている行が分かる', () => {
  const hunks = [hunk(3, 3, ' a', '-b', ' c'), hunk(10, 9, ' a', '+b', ' 1', ' 2', ' 3')];
  const gaps = (after: number | null) => gapsOf(hunks, after).map((gap) => gap && [gap.old, gap.new, gap.count]);
  assert.deepEqual(gaps(20), [[1, 1, 2], [6, 5, 4], [14, 14, 7]]);
  assert.deepEqual(gaps(13), [[1, 1, 2], [6, 5, 4], null]);
  assert.deepEqual(gaps(null).at(-1), [14, 14, null], 'まだ中身を読んでいない');
  assert.equal(gapsOf([hunk(3, 3, ' 1', ' 2', ' 3', '-b', ' 4', ' 5')], null).at(-1), null, '後ろが 3 行より少なければ、終わりまで出ている');
  // 新しいファイル、全部を消したファイル、差分の無いファイル
  assert.deepEqual(gapsOf([hunk(0, 1, '+a', '+b')], 2), [null, null]);
  assert.deepEqual(gapsOf([hunk(1, 0, '-a')], 0), [null, null]);
  assert.deepEqual(gapsOf([], 5), [null]);
});

test('変わった 1 行の、違う所だけが分かる', () => {
  const part = (before: string, after: string) => {
    const found = changedPart(before, after);
    return found && [before.slice(...found.before), after.slice(...found.after)];
  };
  assert.deepEqual(part('const a = 1;', 'const a = 23;'), ['1', '23']);
  assert.deepEqual(part('foo(bar)', 'foo(bar, baz)'), ['', ', baz']);
  assert.deepEqual(part('色は赤です', '色は青です'), ['赤', '青']);
  assert.deepEqual(part('ab😀', 'ab😁'), ['😀', '😁']);
  assert.equal(part('  return a;', '  let x = 5;'), null, '別の行');
  assert.equal(part('a'.repeat(2000), 'aab'), null);
  assert.equal(part('aab', 'a'.repeat(2000)), null);
});

test('前後に共通する文字と数字を合わせて UTF-16 で 2 単位あれば、違う所だけを示す', () => {
  assert.deepEqual(changedPart('・あ、x。３！', '・あ、yz。３！'), { before: [3, 4], after: [3, 5] });
  assert.deepEqual(changedPart('𠮷:x', '𠮷:y'), { before: [3, 4], after: [3, 4] });
  assert.deepEqual(changedPart('x𝟘', 'yz𝟘'), { before: [0, 1], after: [0, 2] });
  assert.equal(changedPart('。あ！x😀', '。あ！y😀'), null);
  assert.equal(changedPart('  (x);', '  (y);'), null);
  assert.deepEqual(changedPart('ab\ud800x\udc00', 'ab\ud800yz\udc00'), { before: [2, 5], after: [2, 6] });
  // 孤立したサロゲートが前後の共通部分をつなぐと 1 文字になる場合も、つないでから数える。
  assert.deepEqual(changedPart('\ud840\ud840x\udcb7\udcb7', '\ud840\ud840y\udcb7\udcb7'), { before: [1, 4], after: [1, 4] });
});

test('長い行でも前後の共通部分を重ねず、どちらかが 1000 を超えたら強調しない', () => {
  const start = 'あ'.repeat(731);
  const end = 'い'.repeat(268);
  assert.deepEqual(changedPart(start + 'x' + end, start + end), { before: [731, 732], after: [731, 731] });
  assert.deepEqual(changedPart(start, start + 'あ'), { before: [731, 731], after: [731, 732] });
  assert.equal(changedPart(start + 'xy' + end, start + end), null);
  assert.equal(changedPart(start + end, start + 'xy' + end), null);
});

test('CLI から渡された、形の違うものは、コミットしていない変更として見せる', () => {
  for (const data of [null, 'x', {}, { scope: 'staged' }, { scope: { kind: 'x' } }, { scope: { kind: 'commit' } }]) assert.deepEqual(diffData(data), { scope: { kind: 'uncommitted' }, path: null, turn: 0 });
  assert.deepEqual(diffData({ scope: { kind: 'commit', id: 'a' }, path: 'b', turn: 2 }), { scope: { kind: 'commit', id: 'a' }, path: 'b', turn: 2 });
});

test('CLI で渡したブランチの起点は、文字列か指定なしだけを受け取る', () => {
  for (const scope of [{ kind: 'branch' }, { kind: 'branch', base: null }, { kind: 'branch', base: 'main' }]) assert.deepEqual(diffData({ scope }).scope, scope);
  for (const base of [1, true, [], {}]) assert.deepEqual(diffData({ scope: { kind: 'branch', base }, path: 'b', turn: 2 }), { scope: { kind: 'uncommitted' }, path: 'b', turn: 2 });
});

const patch = (...hunks: Hunk[]): Patch => ({ hunks, binary: false, cut: false, modes: null, version: '' });
const row = (one: DiffRow) => (one.type === 'gap' ? `⋯${one.gap.old}|${one.gap.new}|${one.gap.count ?? '?'}` : one.type === 'line' ? shown(one.line) : `${shown(one.pair.left)}  ${shown(one.pair.right)}`);

test('長い行の途中の絵文字を、上下でも左右でも途中で切らずに強調する', () => {
  const start = 'x'.repeat(457);
  const end = 'あ'.repeat(540);
  const one = patch(hunk(1, 1, `-${start}😀${end}`, `+${start}😁!${end}`));
  const ranges = [[457, 459], [457, 460]];
  assert.deepEqual(diffRows(one, false).map((r) => r.type === 'line' && r.part), ranges);
  const [pair] = diffRows(one, true);
  assert.deepEqual(pair.type === 'pair' && [pair.left, pair.right], ranges);
});

test('まとまりをまたいでも、単一列では元の順番を保ち、左右では増減の違う行を揃える', () => {
  const one = patch(hunk(1, 1, '-a\r', '-b', '+A\r'), hunk(5, 4, ' c\r', '-d', '+D\r', '\\ No newline'));
  assert.deepEqual(diffRows(one, false).map(row), ['1||-a', '2||-b', '|1|+A', '⋯3|2|2', '5|4| c', '6||-d', '|5|+D\r⏎']);
  assert.deepEqual(diffRows(one, true).map(row), ['1||-a  |1|+A', '2||-b  ', '⋯3|2|2', '5|4| c  5|4| c', '6||-d  |5|+D\r⏎']);
});

test('隠れている行を、上からも下からも、少しずつ開ける', () => {
  const text = Array.from({ length: 30 }, (_, i) => `${i + 1}`);
  const one = patch(hunk(10, 10, ' 10', ' 11', ' 12', '+x', ' 13', ' 14', ' 15'));
  const rows = (opened: Opened[], lines: string[] | null = text) => diffRows(one, false, opened, lines).map(row);
  assert.deepEqual(rows([], null), ['⋯1|1|9', '10|10| 10', '11|11| 11', '12|12| 12', '|13|+x', '13|14| 13', '14|15| 14', '15|16| 15', '⋯16|17|?']);
  assert.equal(rows([]).at(-1), '⋯16|17|14');
  assert.deepEqual(rows([{ from: 1, to: 2 }, { from: 8, to: 9 }]).slice(0, 5), ['1|1| 1', '2|2| 2', '⋯3|3|5', '8|8| 8', '9|9| 9']);
  assert.deepEqual(rows([{ from: 5, to: 40 }]).slice(0, 7), ['⋯1|1|4', '5|5| 5', '6|6| 6', '7|7| 7', '8|8| 8', '9|9| 9', '10|10| 10']);
  assert.equal(rows([{ from: 5, to: 40 }]).at(-1), '29|30| 30');
  assert.deepEqual(rows([{ from: 1, to: 3 }], null)[0], '⋯1|1|9', '中身を読むまでは、開かない');
  assert.deepEqual(diffRows(one, true, [{ from: 9, to: 9 }], text).slice(0, 2).map(row), ['⋯1|1|8', '9|9| 9  9|9| 9']);
});

/** どこから送っても、今の行を除いた一番近い始まりに移る。読み直す前の、もう無い行からも。 */
function checkSteps(rows: Parameters<typeof changeIn>[0], starts: number[]) {
  assert.equal(rows.some(isChanged), starts.length > 0);
  for (const from of [-1, ...rows.keys(), rows.length + 10, Infinity]) {
    assert.equal(changeIn(rows, from, 1), starts.find((i) => i > from), `${from} →`);
    assert.equal(changeIn(rows, from, -1), starts.findLast((i) => i < from), `${from} ←`);
  }
}

test('変更箇所の始まりが分かり、行の終わりの CR は、片方だけにあるときに見せる', () => {
  const rows = diffRows(patch(hunk(1, 1, ' a\r', '-b\r', '+B\r', ' c', '-d', '+d\r')), false);
  assert.deepEqual(rows.map(row), ['1|1| a', '2||-b', '|2|+B', '3|3| c', '4||-d', '|4|+d\r']);
  checkSteps(rows, [1, 4]);
  checkSteps(diffRows(patch(hunk(1, 1, ' a', '-b', '+B', ' c', '-d')), true), [1, 3]);
});

test('変更箇所を前後に移るとき、メモと書く欄は飛ばし、隠れた行で区切る', () => {
  checkSteps([], []);
  for (const split of [false, true]) {
    const rows = diffRows(patch(hunk(1, 1, '+a', '+b'), hunk(10, 12, '-c')), split);
    checkSteps(rows, [0, 3]);
    checkSteps([{ type: 'write' }, rows[0]!, { type: 'note' }, { type: 'write' }, ...rows.slice(1)], [1, 6]);
    checkSteps([...diffRows(patch(hunk(2, 2, ' a')), split), { type: 'note' }, { type: 'write' }], []);
  }
});

test('近くに変更箇所があれば、ファイルの端まで探さない', () => {
  const rows = diffRows(patch(hunk(1, 1, ' a', ' b', '+c', ' d', '+e', ' f')), false);
  const outside = { get: () => assert.fail('移動先より遠い行を読んだ') };
  Object.defineProperty(rows, 0, outside);
  Object.defineProperty(rows, rows.length - 1, outside);
  assert.equal(changeIn(rows, 2, 1), 4);
  assert.equal(changeIn(rows, 4, -1), 2);
});
