import assert from 'node:assert/strict';
import { test } from 'node:test';
import type { Worktree } from './workspace.ts';
import { countIdle, daysSince, inOrder, isDone, isRemovable } from './worktrees.ts';

const now = 100 * 86400 * 1000;
const at = (days: number) => 86400 * (100 - days);
const one = (folder: string, more: Partial<Worktree>): Worktree => ({ project: 1, folder, branch: null, task: null, made: true, merged: false, used: at(10), busy: false, problem: null, saveable: false, idle: false, ...more });
const changed = { problem: { key: 'error-worktree-changed' } };

test('いらなそうな順に並び、選んでよいものだけを勧める', () => {
  const all = [
    one('locked', { merged: true, problem: { key: 'error-worktree-pinned' } }),
    one('changed', { ...changed, saveable: true, merged: true }),
    one('ahead', {}),
    one('fresh', { merged: true, used: at(0.5) }),
    one('busy', { merged: true, busy: true }),
    one('old', { merged: true, used: at(30) }),
  ];
  assert.deepEqual(
    inOrder(all).map(({ folder }) => folder),
    ['old', 'fresh', 'ahead', 'changed', 'locked', 'busy'],
  );
  assert.deepEqual(
    all.filter((each) => isDone(each, now)).map(({ folder }) => folder),
    ['old'],
    '作ったばかりのものは、勧めない',
  );
  assert.deepEqual(
    all.filter(isRemovable).map(({ folder }) => folder),
    ['changed', 'ahead', 'fresh', 'old'],
  );
  assert.deepEqual([at(30), at(0.5), at(-1)].map((used) => daysSince(used, now)), [30, 0, 0]);
});

test('自動で消すものの数を、決める前に数える', () => {
  const all = [one('a', { idle: true, used: at(30) }), one('b', { idle: true, used: at(7), project: 2 }), one('c', { merged: true, used: at(90) })];
  assert.deepEqual([7, 30, 31].map((days) => countIdle(all, days, null, now)), [2, 1, 0]);
  assert.equal(countIdle(all, 7, 2, now), 1);
});
