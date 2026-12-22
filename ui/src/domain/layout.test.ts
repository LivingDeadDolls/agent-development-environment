import assert from 'node:assert/strict';
import { test } from 'node:test';
import { arrange, resized, type LayoutNode } from './layout.ts';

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
