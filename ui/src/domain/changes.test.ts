import assert from 'node:assert/strict';
import { test } from 'node:test';
import { changeRows, pathOf, type Area, type ChangedFile, type ChangeRow } from './changes.ts';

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
  assert.deepEqual(rows.map(pathOf), [null, 'src/main/java/', 'src/main/java/x/', 'src/main/java/x/B.java', 'src/main/java/A.java', 'README']);
  assert.deepEqual(shown(changeRows(unstaged, true, new Set([rows[1].id]))), ['[unstaged 3]', ' src/main/java/ 閉', ' README']);
});

test('打った文字で絞ると、前の名前でも見つかる', () => {
  const all = [...files, file('staged', 'new', { old: 'OLD', kind: 'renamed' })];
  assert.deepEqual(shown(changeRows(all, false, new Set(), ' old ')), ['[staged 1]', ' new']);
  assert.deepEqual(changeRows(all, false, new Set(), 'zzz'), []);
});
