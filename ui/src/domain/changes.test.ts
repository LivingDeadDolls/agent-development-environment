import assert from 'node:assert/strict';
import { test } from 'node:test';
import { amounts, type Area, type ChangedFile, type ChangeRow, changeRows, sortOf, targetsOf } from './changes.ts';

const file = (area: Area, path: string, more: Partial<ChangedFile> = {}): ChangedFile => ({ area, path, old: null, kind: 'changed', added: 1, deleted: 0, submodule: false, sides: null, ...more });
const shown = (rows: ChangeRow[]) =>
  rows.map((row) => {
    if (row.type === 'group') return `[${row.area} ${row.count}${row.open ? '' : ' 閉'}]`;
    return `${' '.repeat(row.depth + 1)}${row.name}${row.type === 'folder' ? `/${row.open ? '' : ' 閉'}` : row.folder && ` (${row.folder})`}`;
  });

const files = [file('untracked', 'b10'), file('untracked', 'b9'), file('unstaged', 'src/main/java/A.java'), file('unstaged', 'src/main/java/x/B.java'), file('unstaged', 'README'), file('staged', 'src/main/java/A.java')];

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

test('テストと、作られたファイルを、名前で見分けて数える', () => {
  const sorts = (paths: string[]) => paths.map(sortOf);
  assert.deepEqual(sorts(['src/a.rs', 'src/latest.ts', 'docs/contest.md', 'src/protest/a.ts', 'src/testing.ts', 'Test.java']), ['code', 'code', 'code', 'code', 'code', 'code']);
  assert.deepEqual(new Set(sorts(['a.test.ts', 'tests/a.rs', 'src/tests.rs', 'x_test.go', 'test_x.py', 'LoginTest.java', 'src/__snapshots__/a.snap', 'e2e/a.mjs', 'spec/a_spec.rb', 'conftest.py'])), new Set(['test']));
  assert.deepEqual(new Set(sorts(['Cargo.lock', 'ui/pnpm-lock.yaml', 'dist/a.js', 'a.min.js', 'src/phrases.gen.rs', 'a.pb.go', 'a_pb2.py', 'go.sum'])), new Set(['generated']));
  const file = (path: string, added: number | null, deleted: number | null) => ({ area: 'unstaged', path, old: null, kind: 'changed', added, deleted, submodule: false, sides: null }) as const;
  assert.deepEqual(amounts([file('a.rs', 1, 2), file('b.rs', 3, 0), file('a.test.ts', 5, 0), file('logo.png', null, null)]), [{ sort: 'code', added: 4, deleted: 2 }, { sort: 'test', added: 5, deleted: 0 }]);
});
