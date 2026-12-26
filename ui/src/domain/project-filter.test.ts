import assert from 'node:assert/strict';
import { test } from 'node:test';
import { filterProjects } from './project-filter.ts';

const board = {
  projects: ['web-app', 'cli', '\u30ab\u3099イド'].map((name, id) => ({ id, name, path: `/w/${name}` })),
  tasks: [
    { id: 1, project: 0, title: 'ログインを直す' },
    { id: 2, project: 0, title: 'CSV を出す' },
    { id: 3, project: 1, title: 'bump deps' },
  ],
};
const found = (query: string) => filterProjects(board, query).map((g) => [g.project.id, ...g.tasks.map((t) => t.id)]);

test('検索語が無ければ全部。タスクの無いプロジェクトも残す', () => {
  assert.deepEqual([found(''), found('  ')], [[[0, 1, 2], [1, 3], [2]], [[0, 1, 2], [1, 3], [2]]]);
});

test('プロジェクト名ならタスクを全部、タスク名ならそのタスクだけ', () => {
  assert.deepEqual([found('WEB'), found('ログイン '), found('ｂｕｍｐ'), found('無い')], [[[0, 1, 2]], [[0, 1]], [[1, 3]], []]);
});

test('macOS のフォルダ名の、分かれた濁点も見つかる', () => {
  assert.deepEqual(found('ガイド'), [[2]]);
});

test('プロジェクトの並びとタスクの追加順を保ち、一覧にないプロジェクトのタスクは出さない', () => {
  const [web, cli] = board.projects;
  const first = { id: 5, project: web.id, title: 'ＣＬＩ の設定' };
  const last = { id: 4, project: web.id, title: 'cli の修正' };
  const tasks = [first, { id: 6, project: 99, title: 'cli' }, ...board.tasks, last];
  assert.deepEqual(filterProjects({ projects: [cli, web], tasks, opened: null }, 'cli'), [
    { project: cli, tasks: [board.tasks[2]] },
    { project: web, tasks: [first, last] },
  ]);
});
