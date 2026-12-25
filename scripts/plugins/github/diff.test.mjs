// PR の差分の読み方
import assert from 'node:assert/strict';
import { test } from 'node:test';
import { breakdown, changedIn, fill, follow, markOf, matesOf, pairsOf, rowsOf, sortOf, spans } from '../../../plugins/github/page/diff.js';

const PATCH = `@@ -3,4 +3,5 @@ function a() {
 3
-4
+four
+4.5
 5
 6
@@ -20,2 +21,2 @@
-20
+twenty
 21
\\ No newline at end of file`;
const short = (rows) => rows.map(({ kind, old, new: now, text, from, count }) => (kind === 'gap' ? `… ${from}+${count}` : `${old ?? ''}|${now ?? ''} ${kind[0]} ${text}`));

test('差分を、前と後の行の番号が付いた行にし、見せていない所を、間に入れる', () => {
  assert.deepEqual(short(rowsOf(PATCH)), ['… 1+2', '3|3 s 3', '4| r 4', '|4 a four', '|5 a 4.5', '5|6 s 5', '6|7 s 6', '… 8+13', '20| r 20', '|21 a twenty', '21|22 s 21', '| n ', '… 23+null']);
  // 新しいファイルと、消したファイル
  assert.deepEqual(short(rowsOf('@@ -0,0 +1,2 @@\n+a\n+b', { whole: true })), ['|1 a a', '|2 a b']);
  assert.deepEqual(short(rowsOf('@@ -1,2 +0,0 @@\n-a\n-b', { whole: true })), ['1| r a', '2| r b']);
  assert.deepEqual(rowsOf(undefined), []);
});

test('まとめてコメントできるのは、差分に続けて出ている行だけ', () => {
  const rows = rowsOf(PATCH);
  assert.deepEqual([spans(rows, 'RIGHT', 3, 7), spans(rows, 'LEFT', 3, 5), spans(rows, 'RIGHT', 7, 21), spans(rows, 'RIGHT', 4, 4), spans(rows, 'RIGHT', 4, 99)], [true, true, false, false, false]);
  // 広げて見ている行は、差分の外
  const wide = fill(rows, rows[0], ['n1', 'n2']);
  assert.deepEqual([wide[0].far, spans(wide, 'RIGHT', 2, 3)], [true, false]);
});

test('新しい版では、書きかけのコメントは、同じ文のいちばん近い行に付いていく', () => {
  // 4 行目の前に 1 行増え、20 の塊は消えた
  const rows = rowsOf('@@ -3,4 +3,6 @@\n 3\n+new\n-4\n+four\n+4.5\n 5\n 6\n@@ -40,0 +42,1 @@\n+four');
  const draft = { path: 'a', side: 'RIGHT', line: 4, start: null, body: 'x', ...markOf(rowsOf(PATCH), { side: 'RIGHT', line: 4 }) };
  assert.deepEqual([draft.text, draft.near], ['four', [null, '3', '4.5', '5']]);
  // 「four」は 2 か所にあるが、前後の行が合うのは 1 つだけ
  assert.deepEqual(follow(draft, rows), { ...draft, line: 5, lost: false });
  const wide = { ...draft, line: 5, start: 4, ...markOf(rowsOf(PATCH), { side: 'RIGHT', line: 5 }) };
  assert.deepEqual(follow(wide, rows), { ...wide, line: 6, start: 5, lost: false });
  // 無くなった行と、どれか決まらない行は、違う行に付けずに、確かめてもらう
  assert.equal(follow({ ...draft, line: 21, text: 'twenty' }, rows).lost, true);
  const same = rowsOf('@@ -1,0 +1,7 @@\n+a\n+return null;\n+}\n+\n+a\n+return null;\n+}');
  assert.equal(follow({ ...draft, line: 2, text: 'return null;', near: [null, 'a', '}', ''] }, same).line, 2);
  assert.equal(follow({ ...draft, line: 2, text: 'return null;', near: [null, 'a', '}', null] }, same).lost, true);
  // 消えた関数の行と同じ文が、関係の無い所に 1 つだけある。前後が合わないものには付けない
  const before = ['  const a = 1;', '  if (!a) return 0;', '  return null;', '}', '', 'function a() {'];
  const gone = rowsOf(`@@ -0,0 +1,12 @@\n${[...before, ...before.map((text) => text.replace('a', 'b'))].map((text) => `+${text}`).join('\n')}`);
  const left = rowsOf(`@@ -0,0 +1,5 @@\n${['  const user = me();', '  log(user);', '  return null;', '}', 'end'].map((text) => `+${text}`).join('\n')}`);
  for (const line of [3, 4]) assert.equal(follow({ side: 'RIGHT', line, start: null, ...markOf(gone, { side: 'RIGHT', line }) }, left).lost, true, `${line}`);
  // 前後が全部変わっても、1 つしか無い、見分けの付く文なら付いていく
  const clear = markOf(rowsOf('@@ -0,0 +1,3 @@\n+a\n+  return redirect(safe(next));\n+b'), { side: 'RIGHT', line: 2 });
  assert.equal(follow({ side: 'RIGHT', line: 2, start: null, ...clear }, rowsOf('@@ -0,0 +1,3 @@\n+x\n+y\n+  return redirect(safe(next));')).line, 3);
  // もともと、ファイル全体へのもの
  assert.deepEqual(follow({ ...draft, line: null }, []), { ...draft, line: null });
});

test('見せていない所を、中身で埋める', () => {
  const lines = Array.from({ length: 25 }, (_, i) => `n${i + 1}`);
  const rows = rowsOf(PATCH);
  const [top] = rows;
  assert.deepEqual(short(fill(rows, top, lines)).slice(0, 3), ['1|1 s n1', '2|2 s n2', '3|3 s 3']);
  const middle = rows.find(({ from }) => from === 8);
  const some = fill(rows, middle, lines, 5);
  assert.deepEqual(short(some).slice(7, 14), ['7|8 s n8', '8|9 s n9', '9|10 s n10', '10|11 s n11', '11|12 s n12', '… 13+8', '20| r 20']);
  const end = rows.at(-1);
  assert.deepEqual(short(fill(rows, end, lines)).slice(-3), ['22|23 s n23', '23|24 s n24', '24|25 s n25']);
});

test('左右に並べるときと、1 行の中で変わった所', () => {
  const rows = rowsOf(PATCH);
  assert.deepEqual(pairsOf(rows).slice(1, 4).map((pair) => pair.map((row) => row?.text ?? null)), [['3', '3'], ['4', 'four'], [null, '4.5']]);
  assert.equal(matesOf(rows).get(rows.find(({ text }) => text === '4')), 'four');
  assert.deepEqual(changedIn("  return redirect('/');", '  return redirect(next);'), ['  return redirect(', "'/'", ');']);
  assert.deepEqual(changedIn('abc', 'xyz'), ['abc', '', ''], 'ほとんど違う行');
  assert.deepEqual(changedIn('同じ文の、終わりに🙂を足す', '同じ文の、終わりに🙃を足す'), ['同じ文の、終わりに', '🙂', 'を足す']);
  assert.deepEqual(changedIn('a', undefined), ['a', '', '']);
});

test('変わった行を、コード・試験・文書・生成したものに分けて数える', () => {
  assert.deepEqual(['src/a.ts', 'src/a.test.ts', 'tests/b.py', 'pkg/a_test.go', 'README.md', 'docs/x.png', 'pnpm-lock.yaml', 'src/a.gen.ts', 'src/latest.ts', 'src/docker.ts'].map(sortOf), ['code', 'test', 'test', 'test', 'doc', 'doc', 'made', 'made', 'code', 'code']);
  assert.deepEqual(breakdown([{ filename: 'a.ts', additions: 3, deletions: 1 }, { filename: 'b.ts', additions: 2, deletions: 0 }, { filename: 'a.test.ts', additions: 9, deletions: 9 }]), [{ sort: 'code', additions: 5, deletions: 1, files: 2 }, { sort: 'test', additions: 9, deletions: 9, files: 1 }]);
});
