import assert from 'node:assert/strict';
import { test } from 'node:test';
import { arrange, duration, type Front, half, headingName, labelOf, type LayoutNode, mostUrgent, neighbor, panesOf, resized, sameFronts, sideAt, type Status, statusByTask, tabName, valueOf } from './layout.ts';

test('入れ子の分割を、すき間なく並べる', () => {
  const pane = (id: number): LayoutNode => ({ pane: { id, kind: 'x', number: 1 } });
  const root: LayoutNode = {
    split: { id: 1, direction: 'right', ratio: 0.25, children: [pane(2), { split: { id: 3, direction: 'down', ratio: 0.5, children: [pane(4), pane(5)] } }] },
  };
  const { panes, borders } = arrange(root);
  assert.deepEqual(
    panes.map(({ pane, at }) => [pane.id, at.x, at.y, at.width, at.height]),
    [
      [2, 0, 0, 0.25, 1],
      [4, 0.25, 0, 0.75, 0.5],
      [5, 0.25, 0.5, 0.75, 0.5],
    ],
  );
  assert.deepEqual(
    borders.map(({ split, at }) => [split.id, at.x, at.width]),
    [
      [1, 0, 1],
      [3, 0.25, 0.75],
    ],
  );
  assert.deepEqual(
    panesOf({ id: 9, root, focused: 2 }).map(({ id }) => id),
    [2, 4, 5],
  );
  assert.deepEqual(
    arrange(resized(root, 3, 0.1)).panes.map(({ at }) => at.height),
    [1, 0.1, 0.9],
  );
});

test('隣のペインは、向きの側で、真ん中に接しているもの', () => {
  const pane = (id: number): LayoutNode => ({ pane: { id, kind: 'x', number: 1 } });
  const split = (direction: 'right' | 'down', ratio: number, ...children: [LayoutNode, LayoutNode]): LayoutNode => ({ split: { id: 9, direction, ratio, children } });
  // 左に 1、右の上に 2、右の下に 3 と 4
  const { panes } = arrange(split('right', 0.3, pane(1), split('down', 0.6, pane(2), split('right', 0.5, pane(3), pane(4)))));
  const from = (id: number) => (['left', 'right', 'up', 'down'] as const).map((side) => neighbor(panes, id, side));
  assert.deepEqual([1, 2, 3, 4].map(from), [
    [undefined, 2, undefined, undefined],
    [1, undefined, undefined, 4],
    [1, 4, 2, undefined],
    [3, undefined, 2, undefined],
  ]);
  assert.equal(neighbor(panes, 7, 'left'), undefined);
});

test('端に落とすとその側に分け、真ん中には落とせない', () => {
  assert.deepEqual([[0.1, 0.5], [0.9, 0.5], [0.5, 0.1], [0.5, 0.95], [0.5, 0.5], [0.2, 0.1]].map(([x, y]) => sideAt(x, y)), ['left', 'right', 'up', 'down', null, 'up']);
  const at = { x: 0.5, y: 0, width: 0.5, height: 1 };
  assert.deepEqual(half(at, 'right'), { x: 0.75, y: 0, width: 0.25, height: 1 });
  assert.deepEqual(half(at, 'down'), { x: 0.5, y: 0.5, width: 0.5, height: 0.5 });
});

test('同じ名前のペインは、その中での番号で見分ける', () => {
  const pane = (number: number, command: string | null, title: string | null = null) => ({ number, command, title });
  const panes = [pane(3, 'claude'), pane(1, 'claude'), pane(2, null), pane(4, 'vim'), pane(5, 'claude', '直す'), pane(6, 'codex', '直す'), pane(7, 'claude')];
  assert.deepEqual(
    panes.map((pane) => labelOf(pane, panes).number),
    [2, 1, 2, 1, 1, 2, 3],
  );
});

test('タブの表示はペインの番号で比べ、並べ替えと、追加・削除・入れ替わりを見分ける', () => {
  const a: Front = { command: 'run', title: 'build', label: 'one', status: 'blocked', message: 'ok?' };
  const b: Front = { command: null, title: null, label: null, status: null, message: null };
  const previous = { 3: a, 7: b };
  assert.ok(sameFronts(previous, [7, 3], [{ ...b }, { ...a }]));
  assert.ok(!sameFronts(previous, [7, 3], [a, b]));
  assert.ok(!sameFronts(previous, [3, 8], [a, b]));
  assert.ok(!sameFronts(previous, [3, 7, 8], [a, b, b]));
  assert.ok(!sameFronts(previous, [3], [a]));
  for (const key of Object.keys(a)) {
    assert.ok(!sameFronts(previous, [3, 7], [{ ...a, [key]: null }, b]), key);
  }
});

test('まとめた印は、利用者を待っているものを先に見せる', () => {
  assert.deepEqual([mostUrgent(['done', 'working', 'blocked', 'error']), mostUrgent(['done', 'working']), mostUrgent([])], ['blocked', 'working', null]);
});

test('開いているタスクの完了とエラーを除いてから、タスクごとに印を決める', () => {
  const panes: [number, Status][] = [[1, 'error'], [2, 'done'], [1, 'working'], [3, 'blocked'], [3, 'error'], [2, 'error']];
  const first = statusByTask(panes, 1);
  assert.deepEqual(first, new Map([[1, 'working'], [2, 'error'], [3, 'blocked']]));
  assert.deepEqual(statusByTask(panes.toReversed(), 1), first);
  assert.deepEqual(statusByTask(panes, 2), new Map([[1, 'error'], [3, 'blocked']]));
  // 折りたたんだプロジェクトには、その中のタスクだけをまとめて出す
  const folded = (tasks: number[]) => mostUrgent(tasks.map((id) => first.get(id)));
  assert.deepEqual([folded([1, 2, 4]), folded([1, 3]), folded([4])], ['error', 'blocked', null]);
});

test('見出しの名前は、自分で付けたもの、していること、題、エージェント、フォルダの順', () => {
  const heading = { name: 'コスト・レイテンシ削減', items: [], more: [] };
  const names: [Parameters<typeof headingName>, string | null][] = [
    [['自分の', heading, '題', 'Claude Code', 'web'], '自分の'],
    [['', heading, '題', 'Claude Code', 'web'], 'コスト・レイテンシ削減'],
    [[undefined, { items: [], more: [] }, '題', 'Claude Code', 'web'], '題'],
    [[undefined, null, 'web', 'Codex', 'web'], 'Codex'],
    [[undefined, null, null, 'Codex', 'web'], 'Codex'],
    [[undefined, null, 'PR の確認 | web', 'Codex', 'web'], 'PR の確認'],
    [[undefined, null, 'README.md - Nvim', null, 'web'], 'README.md - Nvim'],
    [[undefined, null, null, null, 'web'], 'web'],
    [[undefined, null, null, null, null], null],
  ];
  for (const [given, expected] of names) assert.equal(headingName(...given), expected);
});

test('見出しの値は、文か、残りの時間', () => {
  const values = [{ text: '42%' }, { until: 1299 }, { until: 900 }].map((value) => valueOf({ title: '', ...value }, 1000));
  assert.deepEqual(values, ['42%', '4:59', '0:00']);
});

test('かかった時間は、長さで書き方を変える', () => {
  assert.deepEqual([-1, 0, 45.9, 60, 65, 3599, 3600, 3900, 36000].map(duration), ['0s', '0s', '45s', '1m 00s', '1m 05s', '59m 59s', '1h 00m', '1h 05m', '10h 00m']);
});

test('タブの名前は、自分で付けたもの、紐付けた番号、短い名前、エージェントの順。ほかは題', () => {
  const front = { title: 'PR #10555の内容を確認する', name: 'PRの内容確認' };
  const names = [tabName('自分の', front, '#7', 'Codex'), tabName('', front, '#7', 'Codex'), tabName(undefined, front, '', 'Codex'), tabName(undefined, { ...front, name: null }, '', 'Codex'), tabName(undefined, front, '#7', null), tabName(undefined, undefined, '#7', null)];
  assert.deepEqual(names, ['自分の', '#7', 'PRの内容確認', 'Codex', 'PR #10555の内容を確認する', null]);
});
