import assert from 'node:assert/strict';
import { test } from 'node:test';
import { changeRows, extendSelection, targetsOf, type Area, type ChangedFile, type ChangeRow } from './changes.ts';

const file = (area: Area, path: string, more: Partial<ChangedFile> = {}): ChangedFile => ({ area, path, old: null, kind: 'changed', added: 1, deleted: 0, submodule: false, sides: null, ...more });
const shown = (rows: ChangeRow[]) =>
  rows.map((row) => {
    if (row.type === 'group') return `[${row.area} ${row.count}${row.open ? '' : ' 閉'}]`;
    return `${' '.repeat(row.depth + 1)}${row.name}${row.type === 'folder' ? `/${row.open ? '' : ' 閉'}` : row.folder && ` (${row.folder})`}`;
  });

const files = [file('untracked', 'b10'), file('untracked', 'b9'), file('unstaged', 'src/main/java/A.java'), file('unstaged', 'src/main/java/x/B.java'), file('unstaged', 'README'), file('staged', 'src/main/java/A.java')];

test('絞り込みで始点が消えた後の範囲選択は、押した行だけが操作の対象になる', () => {
  const rows = changeRows(files, false, new Set(), 'java');
  const last = rows.at(-1)!;
  const { anchor, selected } = extendSelection(rows, 'unstaged README', last);
  assert.deepEqual(targetsOf(last, rows, selected, files, 'java').map((one) => one.path), ['src/main/java/x/B.java']);
  assert.equal(anchor, last.id);
  const first = rows.find((one) => one.id === 'unstaged src/main/java/A.java')!;
  assert.deepEqual([...extendSelection(rows, anchor, first).selected], [first.id, last.id]);
});

test('置き場所ごとに分かれ、数字は大きさの順に並ぶ', () => {
  const rows = changeRows(files, false, new Set());
  assert.deepEqual(shown(rows), ['[staged 1]', ' A.java (src/main/java)', '[unstaged 3]', ' A.java (src/main/java)', ' B.java (src/main/java/x)', ' README', '[untracked 2]', ' b9', ' b10']);
  assert.equal(new Set(rows.map(({ id }) => id)).size, rows.length, 'ステージした後にまた変えたものも、別の行');
  assert.deepEqual(shown(changeRows(files, false, new Set(['staged', 'unstaged']))), ['[staged 1 閉]', '[unstaged 3 閉]', '[untracked 2]', ' b9', ' b10']);
});

test('木にすると、中身が 1 つだけのフォルダはつながり、閉じられる', () => {
  const unstaged = files.filter(({ area }) => area === 'unstaged');
  const rows = changeRows(unstaged, true, new Set());
  assert.deepEqual(shown(rows), ['[unstaged 3]', ' src/main/java/', '  x/', '   B.java', '  A.java', ' README']);
  assert.deepEqual(shown(changeRows(unstaged, true, new Set([rows[1].id]))), ['[unstaged 3]', ' src/main/java/ 閉', ' README']);
});

test('打った文字で絞ると、前の名前でも見つかる', () => {
  const all = [...files, file('staged', 'new', { old: 'OLD', kind: 'renamed' })];
  assert.deepEqual(shown(changeRows(all, false, new Set(), ' old ')), ['[staged 1]', ' new']);
  assert.deepEqual(changeRows(all, false, new Set(), 'zzz'), []);
});

test('閉じた置き場所は並べ替えずに件数を出し、開くと名前順に並ぶ', () => {
  let reads = 0;
  const renamed = file('unstaged', 'b10', { old: 'OLD', kind: 'renamed' });
  const watched = {
    ...renamed,
    get path() {
      reads++;
      return renamed.path;
    },
  };
  const all = [watched, file('unstaged', 'b9')];
  const closed = new Set(['unstaged']);
  for (const tree of [false, true]) {
    reads = 0;
    assert.deepEqual(shown(changeRows(all, tree, closed)), ['[unstaged 2 閉]']);
    assert.equal(reads, 0, '絞り込みがなければ名前を読まない');
    assert.deepEqual(shown(changeRows(all, tree, closed, 'old')), ['[unstaged 1 閉]']);
    assert.deepEqual(shown(changeRows(all, tree, new Set())), ['[unstaged 2]', ' b9', ' b10']);
  }
});

test('押した行の相手は、同じ置き場所の、見えているファイルだけ', () => {
  const all = [...files, file('untracked', 'src/memo'), file('conflicted', 'src/x')];
  const targets = (tree: boolean, pressed: string, chosen: string[] = [], typed = '') => {
    const rows = changeRows(all, tree, new Set(), typed);
    const row = rows.find(({ id }) => id === pressed)!;
    return targetsOf(row, rows, new Set(chosen), all, typed).map(({ area, path }) => `${area} ${path}`);
  };
  assert.deepEqual(targets(false, 'conflicted src/x', ['conflicted src/x']), ['conflicted src/x']);
  assert.deepEqual(targets(true, 'unstaged src/main/java/'), ['unstaged src/main/java/A.java', 'unstaged src/main/java/x/B.java'], 'ほかの置き場所の src/memo は、入れない');
  assert.deepEqual(targets(false, 'unstaged', [], 'a.java'), ['unstaged src/main/java/A.java'], '絞り込んで隠れているものは、入れない');
  assert.deepEqual(targets(false, 'untracked'), ['untracked b10', 'untracked b9', 'untracked src/memo']);
  // 変更と追跡対象外は、一緒に選んでいれば、一緒に操作する
  const chosen = ['unstaged README', 'untracked b9', 'staged src/main/java/A.java'];
  assert.deepEqual(targets(false, 'untracked b9', chosen), ['untracked b9', 'unstaged README']);
  assert.deepEqual(targets(false, 'untracked b10', chosen), ['untracked b10'], '選んでいない行を押した');
  assert.deepEqual(targets(true, 'unstaged src/main/java/', ['unstaged src/main/java/', 'unstaged src/main/java/A.java']).length, 2, '重ねて選んでも、1 つずつ');
});

test('ファイルを複数選ぶと、置き場所とパスが一致する元のファイルを、一覧に並べる前の順で返す', () => {
  const path = 'dir/ a\n\t[*]?\\ ';
  const submodule = file('untracked', 'vendor/lib', { submodule: true });
  const changed = file('unstaged', path);
  const staged = file('staged', path);
  const other = file('staged', 'other');
  const all = [submodule, staged, file('unstaged', path.trimEnd()), file('untracked', path), changed, other];
  const rows = changeRows(structuredClone(all), false, new Set());
  const selected = new Set([`unstaged ${path}`, 'untracked vendor/lib', `staged ${path}`, 'staged other']);
  const targets = (id: string) => targetsOf(rows.find((row) => row.id === id)!, rows, selected, all, '');
  const result = targets(`unstaged ${path}`);
  assert.equal(result.length, 2);
  assert.equal(result[0], submodule);
  assert.equal(result[1], changed);
  assert.deepEqual(targets(`staged ${path}`), [staged, other]);
});

test('木で複数選んでも、閉じたフォルダの中と絞り込みで隠れたファイルは含めず、改名前の名前でも探す', () => {
  const renamed = file('staged', 'src/new', { kind: 'renamed', old: 'src/OLD' });
  const other = file('staged', 'old.txt');
  const all = [renamed, file('staged', 'src/hidden'), file('staged', 'closed/old'), other];
  const rows = changeRows(all, true, new Set(['staged closed/']));
  const selected = new Set(all.map(({ path }) => `staged ${path}`));
  const row = rows.find(({ id }) => id === 'staged src/new')!;
  assert.deepEqual(targetsOf(row, rows, selected, all, ' old '), [renamed, other]);
});

test('フォルダとファイルを重ねて選ぶと、置き場所とパスの区切りを守り、元のファイルを元の順で返す', () => {
  const extra = file('untracked', 'src2/extra');
  const nested = file('unstaged', 'src/lib/a');
  const direct = file('unstaged', 'src/b');
  const all = [extra, file('unstaged', extra.path), nested, file('untracked', nested.path), file('staged', direct.path), direct];
  const rows = changeRows(structuredClone(all), true, new Set());
  const selected = new Set(['unstaged src/', 'unstaged src/lib/', 'unstaged src/lib/a', 'untracked src2/extra', 'staged src/']);
  const row = rows.find(({ id }) => id === 'unstaged src/lib/a')!;
  const targets = targetsOf(row, rows, selected, all, '');
  assert.equal(targets.length, 3);
  assert.equal(targets[0], extra);
  assert.equal(targets[1], nested);
  assert.equal(targets[2], direct);
});

test('閉じたフォルダを複数選ぶと、中のファイルも改名前の名前で絞り、濁点の書き方が違う別のフォルダは含めない', () => {
  const renamed = file('staged', 'ガイド/new', { kind: 'renamed', old: 'OLD' });
  const deep = file('staged', 'a/b/c/old');
  const all = [renamed, file('staged', 'ガイド/hide'), file('staged', 'ガイド/old'.normalize('NFD')), deep];
  const selected = new Set(['staged ガイド/', 'staged a/b/c/']);
  const rows = changeRows(all, true, selected, ' old ');
  const row = rows.find(({ id }) => id === 'staged ガイド/')!;
  assert.deepEqual(targetsOf(row, rows, selected, all, ' old '), [renamed, deep]);
});
