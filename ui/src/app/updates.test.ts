import assert from 'node:assert/strict';
import { after, test } from 'node:test';
import { fileURLToPath } from 'node:url';
import { createServer } from 'vite';

// ほかのテストと同時に動くので、キャッシュを分ける
const vite = await createServer({ root: fileURLToPath(new URL('../..', import.meta.url)), cacheDir: 'node_modules/.vite-updates-test', server: { middlewareMode: true, ws: false }, appType: 'custom', logLevel: 'error' });
after(() => vite.close());

test('開いたときの確認は、頼まれたビルドだけで行い、失敗は知らせない。押して確認したときは、結果を知らせる', async () => {
  const { Updates } = await vite.ssrLoadModule('/src/app/updates.svelte.ts');
  let [possible, asked] = [true, 0];
  let answer: () => string | null = () => null;
  const port = { possible: async () => possible, check: async () => (asked++, answer()) };
  const started = async (check: boolean) => {
    const updates = new Updates(port);
    await updates.start(check);
    return updates;
  };
  await started(false);
  possible = false;
  assert.equal((await started(true)).possible, false);
  assert.equal(asked, 0);

  possible = true;
  assert.deepEqual([(await started(true)).result, asked], [null, 1]);
  answer = () => {
    throw { key: 'error-update-network' };
  };
  const updates = await started(true);
  assert.deepEqual([updates.found, updates.result, updates.checking], [null, null, false]);
  await updates.check();
  assert.equal(updates.result.key, 'error-update-network');
  answer = () => null;
  await updates.check();
  assert.equal(updates.result.key, 'update-latest');
  answer = () => '1.2.3';
  await updates.check();
  assert.deepEqual([updates.found, updates.result], ['1.2.3', null]);
  updates.asking = true;
  await updates.check();
  assert.ok(updates.asking);
  answer = () => null;
  await updates.check();
  assert.deepEqual([updates.found, updates.asking], [null, false], '取り下げられた');
});
