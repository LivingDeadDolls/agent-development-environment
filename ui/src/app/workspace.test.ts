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
