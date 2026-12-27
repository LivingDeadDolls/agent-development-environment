import assert from 'node:assert/strict';
import { test } from 'node:test';
import { landing, sectionsOf, spotOf } from './sections.ts';
import type { Board, Task } from './workspace.ts';

const task = (id: number, project: number, title: string, more: Partial<Task> = {}): Task => ({ id, project, title, folder: null, making: null, pinned: false, archived: null, home: false, ...more });
const board: Board = {
  projects: ['web-app', 'cli', '\u30ab\u3099イド'].map((name, id) => ({ id, name, path: `/w/${name}`, folder_name: name, icon: null })),
  tasks: [task(1, 0, 'ログインを直す'), task(2, 0, 'CSV を出す'), task(3, 1, 'bump deps')],
  opened: null,
};
const found = (query: string, tasks = board.tasks) => sectionsOf({ ...board, tasks }, query).map((s) => [s.key, ...s.tasks.map((t) => t.id)]);

test('検索語が無ければ全部。タスクの無いプロジェクトも残す', () => {
  const all = [['0', 1, 2], ['1', 3], ['2']];
  assert.deepEqual([found(''), found('  ')], [all, all]);
  assert.deepEqual(found('', [...board.tasks, task(4, 2, '', { home: true })]), all, 'プロジェクトのフォルダそのものは、並べない');
});

test('プロジェクト名ならタスクを全部、タスク名ならそのタスクだけ', () => {
  assert.deepEqual([found('WEB'), found('ログイン '), found('ｂｕｍｐ'), found('無い')], [[['0', 1, 2]], [['0', 1]], [['1', 3]], []]);
});

test('macOS のフォルダ名の、分かれた濁点も見つかる', () => {
  assert.deepEqual(found('ガイド'), [['2']]);
});

test('ピン留めは上に、片付けたものは新しい順に下に出て、プロジェクトの段からは消える', () => {
  const tasks = [task(1, 0, 'a', { archived: 5 }), task(2, 0, 'b'), task(3, 1, 'c', { pinned: true }), task(4, 0, 'd', { pinned: true, archived: 9 }), task(5, 0, 'e', { pinned: true })];
  assert.deepEqual(found('', tasks), [['pinned', 3, 5], ['0', 2], ['1'], ['2'], ['archived', 4, 1]]);
  assert.deepEqual(found('web', tasks), [['pinned', 5], ['0', 2], ['archived', 4, 1]], 'プロジェクトの名前で、どの段のものも見つかる');
});

test('スヌーズ中のプロジェクトは、ほかのプロジェクトの下にまとめ、ピン留めは残す', () => {
  const tasks = [task(1, 0, 'a', { archived: 5 }), task(2, 0, 'b'), task(3, 1, 'c'), task(5, 0, 'e', { pinned: true })];
  const shown = (query: string) => sectionsOf({ ...board, tasks }, query, new Set([0])).map(({ key, inside }) => [key, ...(inside ?? []).map((one) => [one.key, ...one.tasks.map(({ id }) => id)])]);
  assert.deepEqual(shown(''), [['pinned'], ['1'], ['2'], ['snoozed', ['0', 2]], ['archived']]);
  assert.deepEqual(shown('cli'), [['1']]);
});

test('検索してもプロジェクトとタスクの並びを保ち、同じ時刻に片付けたものも元の順に出す', () => {
  const tasks = [
    task(9, 1, 'a'),
    task(8, 0, 'ＣＬＩ の設定'),
    task(7, 1, 'b', { archived: 5 }),
    task(6, 0, 'c'),
    task(5, 0, 'cli の修正'),
    task(4, 0, 'cli', { archived: 5 }),
    task(3, 1, 'd', { archived: 9 }),
  ];
  assert.deepEqual(found(' cli ', tasks), [['0', 8, 5], ['1', 9], ['archived', 3, 7, 4]]);
});

test('所属先が一覧にないタスクは、ピン留めと片付け済みの段にだけ出る', () => {
  const tasks = [task(1, 99, 'a'), task(2, 99, 'a', { pinned: true }), task(3, 99, 'old', { pinned: true, archived: 0 })];
  assert.deepEqual(found('', tasks), [['pinned', 2], ['0'], ['1'], ['2'], ['archived', 3]]);
  assert.deepEqual(found('old', tasks), [['archived', 3]]);
});

test('ドラッグしたタスクは、ピン留め・自分のプロジェクト・片付け済みにだけ入る', () => {
  const tasks = [task(1, 0, 'a'), task(2, 1, 'x'), task(3, 0, 'b'), task(4, 0, 'c', { pinned: true }), task(5, 1, 'y', { archived: 1 })];
  const sections = sectionsOf({ ...board, tasks }, '');
  // 片付け済みは、たたんである
  const spots = sections.flatMap((s, i) => [spotOf(i), ...(s.key === 'archived' ? [] : s.tasks.map((t) => t.id))]);
  assert.deepEqual(spots, [-1, 4, -2, 1, 3, -3, 2, -4, -5]);
  const to = (id: number) => (index: number) => landing(tasks.find((t) => t.id === id)!, spots.filter((s) => s !== id), index, tasks, sections);
  const first = { section: 'pinned', before: 4 };
  // 1 を除いた並びは、[ピン留め] 4 [web] 3 [cli] 2 [ガイド] [片付け済み]
  assert.deepEqual([0, 1, 2, 3, 4, 5, 7, 8].map(to(1)), [first, first, { section: 'pinned', before: 5 }, { section: '0', before: 3 }, { section: '0', before: 4 }, null, null, { section: 'archived', before: null }]);
  // 自分しかいない段には、並びの最後として入る
  assert.deepEqual(to(4)(1), { section: 'pinned', before: null });
});
