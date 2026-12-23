import assert from 'node:assert/strict';
import { after, test } from 'node:test';
import { fileURLToPath } from 'node:url';
import { createServer } from 'vite';

// untranslated.test.ts と同時に動くので、キャッシュを分ける
const vite = await createServer({ root: fileURLToPath(new URL('../..', import.meta.url)), cacheDir: 'node_modules/.vite-workspace-test', server: { middlewareMode: true, ws: false }, appType: 'custom', logLevel: 'error' });
after(() => vite.close());

test('選んでいるプロジェクトは、開いているタスクに付いていき、タスクを消しても残る', async () => {
  const { Workspace } = await vite.ssrLoadModule('/src/app/workspace.svelte.ts');
  const workspace = new Workspace({ removeTask: async () => {}, removeProject: async () => {} });
  workspace.board = {
    projects: [1, 2].map((id) => ({ id, name: `${id}`, path: `/${id}` })),
    tasks: [
      { id: 3, project: 1, title: 'a' },
      { id: 4, project: 2, title: 'b' },
    ],
  };
  assert.equal(workspace.project, null);
  workspace.project = 1;
  workspace.task = 4;
  assert.equal(workspace.project, 2);
  await workspace.removeTask(4);
  assert.deepEqual([workspace.task, workspace.project], [null, 2]);
  await workspace.removeTask(3);
  assert.equal(workspace.project, 2, 'ほかのタスクを消しても変わらない');
  await workspace.removeProject(2);
  assert.equal(workspace.project, null);
});

test('その他を閉じるは、選んだペインだけを残し、何かが動いていれば先に確かめる', async () => {
  const { Tabs } = await vite.ssrLoadModule('/src/app/tabs.svelte.ts');
  const pane = (id: number) => ({ pane: { id, kind: 'x', number: id } });
  const split = { split: { id: 9, direction: 'right', ratio: 0.5, children: [pane(1), pane(2)] } };
  const layout = {
    groups: [
      { id: 10, root: split, focused: 1 },
      { id: 11, root: pane(3), focused: 3 },
    ],
    active: 10,
  };
  const closed: number[] = [];
  let busy = true;
  const port = { layout: async () => layout, panesBusy: async () => busy, closePane: async (_: number, id: number) => void closed.push(id) };
  const tabs = new Tabs(1, port, assert.fail);
  await tabs.load();
  await tabs.closeOthers(pane(2).pane);
  assert.deepEqual([closed, tabs.closing.panes.map(({ id }: { id: number }) => id), tabs.closing.others], [[], [1, 3], true]);
  await tabs.closeAsked();
  assert.deepEqual(closed, [1, 3]);
  busy = false;
  await tabs.closeOthers(pane(3).pane);
  assert.deepEqual(closed, [1, 3, 1, 2]);
});
