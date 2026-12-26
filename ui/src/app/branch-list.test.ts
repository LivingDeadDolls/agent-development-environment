import assert from 'node:assert/strict';
import { after, test } from 'node:test';
import { fileURLToPath } from 'node:url';
import { createServer } from 'vite';
import type { Branch } from '../domain/workspace.ts';

// ほかのテストと同時に動くので、キャッシュを分ける
const vite = await createServer({ root: fileURLToPath(new URL('../..', import.meta.url)), cacheDir: 'node_modules/.vite-branch-list-test', server: { middlewareMode: true, ws: false }, appType: 'custom', logLevel: 'error' });
after(() => vite.close());

const branch = (name: string): Branch => ({ name, remote: false, folder: null, task: null });

test('手元のブランチをすぐに出し、取りに行って見つかったものは後ろに足す', async () => {
  const { BranchList } = await vite.ssrLoadModule('/src/app/branch-list.svelte.ts');
  let known = ['main', 'dev'];
  let answer: (fetched: boolean) => void = () => {};
  const list = new BranchList({ branches: async () => known.map(branch), fetchBranches: () => new Promise<boolean>((done) => (answer = done)) });
  const names = () => list.all.map(({ name }: Branch) => name);
  await list.refresh();
  assert.equal(list.state, null, 'プロジェクトを決めるまでは、何もしない');
  await list.load(1);
  const fetching = list.refresh();
  assert.deepEqual([names(), list.state], [['main', 'dev'], 'fetching']);
  known = ['new', 'main', 'dev'];
  answer(true);
  await fetching;
  assert.deepEqual([names(), list.state], [['main', 'dev', 'new'], null]);
  // 取れなくても、手元のものは残る
  const failing = list.refresh();
  answer(false);
  await failing;
  assert.deepEqual([names().length, list.state], [3, 'stale']);
  // 待つ間にプロジェクトを替えたら、前のものの返事は使わない
  const late = list.refresh();
  const reply = answer;
  known = ['other'];
  await list.load(2);
  reply(false);
  await late;
  assert.deepEqual([names(), list.state], [['other'], null]);
});
