import assert from 'node:assert/strict';
import { test } from 'node:test';
import { landing, sectionsOf, shifted, spotOf, type Facts, type Section } from './sections.ts';
import { FIRST_VIEW, type Board, type Task, type View } from './workspace.ts';

const task = (id: number, project: number, title: string, more: Partial<Task> = {}): Task => ({ id, project, title, folder: null, pinned: false, archived: null, snoozed: null, unread: false, muted: false, state: '', note: '', active: 0, parent: null, by_cli: false, auto: false, ...more });
const board: Board = {
  projects: ['web-app', 'cli', '\u30ab\u3099イド'].map((name, id) => ({ id, name, path: `/w/${name}`, folder_name: name, icon: null, group: '' })),
  tasks: [task(1, 0, 'ログインを直す'), task(2, 0, 'CSV を出す'), task(3, 1, 'bump deps')],
  opened: null,
};
const facts = (view: Partial<View> = {}, more: Partial<Facts> = {}): Facts => ({ query: '', view: { ...FIRST_VIEW, ...view }, states: ['todo', 'done'], isOpen: () => false, urgency: () => 4, waiting: () => false, recent: ({ active }) => active, running: () => false, ...more });
const shape = (sections: Section[]) => sections.map(({ key, tasks }) => [key, ...tasks.map(({ id }) => id)]);
const found = (query: string, tasks = board.tasks) => shape(sectionsOf({ ...board, tasks }, facts({}, { query })));
const arranged = (tasks: Task[], view: Partial<View>, more: Partial<Facts> = {}) => shape(sectionsOf({ ...board, tasks }, facts(view, more)));

test('検索語が無ければ全部。タスクの無いプロジェクトも残す', () => {
  const all = [['0', 1, 2], ['1', 3], ['2']];
  assert.deepEqual([found(''), found('  ')], [all, all]);
});

test('プロジェクト名ならタスクを全部、タスク名とメモなら、そのタスクだけ', () => {
  assert.deepEqual([found('WEB'), found('ログイン '), found('ｂｕｍｐ'), found('無い')], [[['0', 1, 2]], [['0', 1]], [['1', 3]], []]);
  assert.deepEqual(found('再現', [task(1, 0, 'a'), task(2, 0, 'b', { note: '再現した' })]), [['0', 2]]);
});

test('macOS のフォルダ名の、分かれた濁点も見つかる', () => {
  assert.deepEqual(found('ガイド'), [['2']]);
});

test('ピン留めは上に、片付けたものは新しい順に下に出て、プロジェクトの段からは消える', () => {
  const tasks = [task(1, 0, 'a', { archived: 5 }), task(2, 0, 'b'), task(3, 1, 'c', { pinned: true }), task(4, 0, 'd', { pinned: true, archived: 9 }), task(5, 0, 'e', { pinned: true })];
  assert.deepEqual(found('', tasks), [['pinned', 3, 5], ['0', 2], ['1'], ['2'], ['archived', 4, 1]]);
  assert.deepEqual(found('web', tasks), [['pinned', 5], ['0', 2], ['archived', 4, 1]], 'プロジェクトの名前で、どの段のものも見つかる');
});

test('スヌーズ中は、片付け済みの上に、早く戻る順に出る', () => {
  const tasks = [task(1, 0, 'a', { snoozed: 0 }), task(2, 0, 'b', { snoozed: 9, pinned: true }), task(3, 1, 'c', { snoozed: 5 }), task(4, 1, 'd', { snoozed: 5, archived: 1 }), task(5, 1, 'e', { snoozed: 0 })];
  assert.deepEqual(found('', tasks), [['0'], ['1'], ['2'], ['snoozed', 3, 2, 1, 5], ['archived', 4]]);
});

test('状態ごとにも、まとめずにも出せる。設定から消した状態も、その名前で出す', () => {
  const tasks = [task(1, 0, 'a'), task(2, 1, 'b', { state: 'done' }), task(3, 0, 'c', { state: '調査' }), task(4, 0, 'd', { state: 'done', pinned: true })];
  assert.deepEqual(arranged(tasks, { group: 'state' }), [['pinned', 4], ['state:done', 2], ['state:調査', 3], ['state:', 1]]);
  assert.deepEqual(arranged(tasks, { group: 'none' }), [['pinned', 4], ['all', 1, 2, 3]]);
});

test('名前・最近・確認の要る順に並べる', () => {
  const tasks = [task(1, 0, 'b 10', { active: 1 }), task(2, 0, 'b 9', { active: 3 }), task(3, 0, 'a', { active: 2 })];
  const order = (sort: View['sort'], more: Partial<Facts> = {}) => arranged(tasks, { sort, group: 'none' }, more)[0].slice(1);
  assert.deepEqual([order('manual'), order('name'), order('recent')], [[1, 2, 3], [3, 2, 1], [2, 3, 1]]);
  const urgency = ({ id }: Task) => (id === 1 ? 0 : 4);
  assert.deepEqual(order('attention', { urgency }), [1, 2, 3]);
  // 乗せている間は、前の時刻を渡して、並びを変えない
  assert.deepEqual(order('attention', { urgency, recent: ({ id }) => id }), [1, 3, 2]);
  // プロジェクトも、最近動いた順にできる
  const later = [...tasks, task(4, 1, 'x', { active: 9 })];
  assert.deepEqual(arranged(later, { projectSort: 'recent' }).map(([key]) => key), ['1', '0', '2']);
});

test('絞り込みは、開いているタスクを残し、検索には効かない', () => {
  const tasks = [task(1, 0, 'a'), task(2, 0, 'b', { folder: '/x' }), task(3, 1, 'c', { by_cli: true }), task(4, 1, 'd')];
  // 絞り込みで空になったプロジェクトは残る（消えたように見えないように）
  assert.deepEqual(arranged(tasks, { filters: ['worktree'] }), [['0', 2], ['1'], ['2']]);
  assert.deepEqual(arranged(tasks, { filters: ['mine'] }, { isOpen: ({ id }) => id === 3 }), [['0', 1, 2], ['1', 3, 4], ['2']]);
  assert.deepEqual(arranged(tasks, { filters: ['mine', 'running'] }, { running: ({ id }) => id > 2 }), [['0'], ['1', 4], ['2']]);
  assert.deepEqual(arranged(tasks, { filters: ['attention'] }, { waiting: ({ id }) => id < 3 }), [['0', 1, 2], ['1'], ['2']]);
  assert.deepEqual(arranged(tasks, { hiddenProjects: [0, 2] }), [['1', 3, 4]]);
  assert.deepEqual(arranged(tasks, { hiddenProjects: [0], filters: ['worktree'] }, { query: 'web' }), [['0', 1, 2]]);
});

test('分けたタスクは親の下に入り、たためる。親が別の段なら、そのまま出る', () => {
  const tasks = [task(1, 0, 'a', { parent: 3 }), task(2, 0, 'b'), task(3, 0, 'c'), task(4, 0, 'd', { parent: 1 }), task(5, 0, 'e', { parent: 6 }), task(6, 0, 'f', { archived: 1 })];
  const rows = (folds: View['folds']) => sectionsOf({ ...board, tasks }, facts({ folds }))[0].rows.map(({ task, depth, children, folded }) => [task.id, depth, children, folded]);
  assert.deepEqual(rows({}), [[2, 0, 0, false], [3, 0, 1, false], [1, 1, 1, false], [4, 2, 0, false], [5, 0, 0, false]]);
  assert.deepEqual(rows({ 'task:3': true }), [[2, 0, 0, false], [3, 0, 1, true], [5, 0, 0, false]]);
  // たたんだ親には、隠れているものの全部（印を出すため）。探しているときは、たたんでいても出す
  const all = { folds: { 'task:3': true, 'task:1': true } };
  assert.deepEqual(sectionsOf({ ...board, tasks }, facts(all))[0].rows.map(({ hidden }) => hidden), [[], [1, 4], []]);
  assert.deepEqual(sectionsOf({ ...board, tasks }, facts(all, { query: 'web' }))[0].rows.map((row) => row.task.id), [2, 3, 1, 4, 5]);
});

test('同じグループのプロジェクトは、1 つ目の所に集まり、まとめてたためる', () => {
  const projects = ['', '仕事', '', '仕事'].map((group, id) => ({ ...board.projects[0], id, name: `${id}`, group }));
  const tasks = [task(1, 1, 'a'), task(2, 3, 'b')];
  const sections = (folds: View['folds']) => shape(sectionsOf({ projects, tasks, opened: null }, facts({ folds })));
  assert.deepEqual(sections({}), [['0'], ['group:仕事', 1, 2], ['1', 1], ['3', 2], ['2']]);
  assert.deepEqual(sections({ 'group:仕事': true }), [['0'], ['group:仕事', 1, 2], ['2']]);
});

test('ドラッグしたタスクは、ピン留め・自分のプロジェクト・片付け済みにだけ入る', () => {
  const tasks = [task(1, 0, 'a'), task(2, 1, 'x'), task(3, 0, 'b'), task(4, 0, 'c', { pinned: true }), task(5, 1, 'y', { archived: 1 })];
  const sections = sectionsOf({ ...board, tasks }, facts());
  // 片付け済みは、たたんである
  const spots = sections.flatMap((s, i) => [spotOf(i), ...(s.open ? s.tasks.map((t) => t.id) : [])]);
  assert.deepEqual(spots, [-1, 4, -2, 1, 3, -3, 2, -4, -5]);
  const to = (id: number, manual?: boolean) => (index: number) => landing(tasks.find((t) => t.id === id)!, spots.filter((s) => s !== id), index, tasks, sections, manual);
  const first = { section: 'pinned', before: 4 };
  // 1 を除いた並びは、[ピン留め] 4 [web] 3 [cli] 2 [ガイド] [片付け済み]
  assert.deepEqual([0, 1, 2, 3, 4, 5, 7, 8].map(to(1)), [first, first, { section: 'pinned', before: 5 }, { section: '0', before: 3 }, { section: '0', before: 4 }, null, null, { section: 'archived', before: null }]);
  // 自分しかいない段には、並びの最後として入る
  assert.deepEqual(to(4)(1), { section: 'pinned', before: null });
  // 手で並べていないときは、ほかの段へ移せるだけ
  assert.deepEqual([1, 3].map(to(1, false)), [first, null]);
});

test('分けたタスクの間に入れると同じ親の下に入り、外に出すと親から出る。自分の下には入らない', () => {
  // 1 の下に 2 と 3、2 の下に 4。5 と 6 は別
  const tasks = [task(1, 0, 'a'), task(2, 0, 'b', { parent: 1 }), task(4, 0, 'd', { parent: 2 }), task(3, 0, 'c', { parent: 1 }), task(5, 0, 'e'), task(6, 1, 'x')];
  const sections = sectionsOf({ ...board, tasks }, facts({ group: 'none' }));
  const spots = [-1, 1, 2, 4, 3, 5, 6];
  assert.deepEqual(sections[0].rows.map((row) => row.task.id), spots.slice(1));
  const to = (id: number) => (index: number) => landing(tasks.find((t) => t.id === id)!, spots.filter((s) => s !== id), index, tasks, sections);
  const at = (before: number | null, more: object = {}) => ({ section: 'all', before, ...more });
  // 5 を除いた並びは、[タスク] 1 2 4 3 6
  assert.deepEqual([1, 2, 3, 4, 5, 6].map(to(5)), [at(1), at(2, { parent: 1 }), at(4, { parent: 2 }), at(3, { parent: 1 }), at(6), at(null)]);
  // 3 を除いた並びは、[タスク] 1 2 4 5 6。同じ親の間と、その並びの終わりなら、親は変わらない
  assert.deepEqual([1, 2, 4, 5].map(to(3)), [at(1, { parent: null }), at(2), at(4), at(6, { parent: null })]);
  // 2 を除いた並びは、[タスク] 1 4 3 5 6。4 は 2 の下にいるので、その前には入らない
  assert.deepEqual([2, 3, 4].map(to(2)), [null, at(3), at(5)]);
  // 1 は、自分の下に入らない。6 は、ほかのプロジェクトのタスクの下に入らない
  assert.deepEqual([1, 2, 3, 4].map(to(1)), [null, null, null, at(5)]);
  assert.deepEqual([1, 2, 3].map(to(6)), [at(1), null, null]);
});

test('上下に動かすと、同じ親のものの間だけで動く', () => {
  const tasks = [task(1, 0, 'a'), task(2, 0, 'b', { parent: 1 }), task(3, 0, 'c', { parent: 1 }), task(4, 0, 'd'), task(5, 0, 'e', { archived: 1 }), task(6, 0, 'f', { archived: 2 })];
  const sections = sectionsOf({ ...board, tasks }, facts());
  const move = (id: number, by: 1 | -1) => shifted(sections.find((s) => s.tasks.some((t) => t.id === id))!, id, by, tasks);
  assert.deepEqual([move(1, 1), move(4, -1), move(2, 1), move(3, -1)], [5, 1, 4, 2]);
  assert.deepEqual([move(1, -1), move(4, 1), move(2, -1), move(3, 1), move(5, -1)], Array(5).fill(undefined));
});

test('状態の段には、どのプロジェクトのタスクも入る', () => {
  const tasks = [task(1, 0, 'a'), task(2, 1, 'x', { state: 'done' })];
  const sections = sectionsOf({ ...board, tasks }, facts({ group: 'state' }));
  assert.deepEqual(shape(sections), [['state:done', 2], ['state:', 1]]);
  assert.deepEqual(landing(tasks[0], [-1, 2, -2], 1, tasks, sections), { section: 'state:done', before: 2 });
});
