import assert from 'node:assert/strict';
import { test } from 'node:test';
import { arrange, half, labelOf, type LayoutNode, resized, sideAt } from './layout.ts';

test('入れ子の分割を、すき間なく並べる', () => {
  const pane = (id: number): LayoutNode => ({ pane: { id, tabs: [], active: 0 } });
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
  assert.deepEqual(arrange(null), { panes: [], borders: [] });
  assert.deepEqual(
    arrange(resized(root, 3, 0.1)).panes.map(({ at }) => at.height),
    [1, 0.1, 0.9],
  );
});

test('端に落とすとその側に分け、真ん中ならその区画に入れる', () => {
  assert.deepEqual([[0.1, 0.5], [0.9, 0.5], [0.5, 0.1], [0.5, 0.95], [0.5, 0.5], [0.2, 0.1]].map(([x, y]) => sideAt(x, y)), ['left', 'right', 'up', 'down', null, 'up']);
  const at = { x: 0.5, y: 0, width: 0.5, height: 1 };
  assert.deepEqual(half(at, 'right'), { x: 0.75, y: 0, width: 0.25, height: 1 });
  assert.deepEqual(half(at, 'down'), { x: 0.5, y: 0.5, width: 0.5, height: 0.5 });
  assert.deepEqual(half(at, null), at);
});

test('同じコマンドが動いているタブは、その中での番号で見分ける', () => {
  const tabs = [
    { number: 3, command: 'claude' },
    { number: 1, command: 'claude' },
    { number: 2, command: null },
    { number: 4, command: 'vim' },
  ];
  assert.deepEqual(
    tabs.map((tab) => labelOf(tab, tabs).number),
    [2, 1, 2, 1],
  );
});
