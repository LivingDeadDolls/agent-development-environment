import assert from 'node:assert/strict';
import { test } from 'node:test';
import type { AppContext } from '../../app/context.ts';
import { quickItems } from './quick-items.ts';

test('よく使うコマンドは、中身の 1 行目と、キーと、指示を受けるもののアイコンを出す', async () => {
  const done: string[] = [];
  const quick = (name: string, run: string, to = '', problem: object | null = null) => ({ name, run, to, place: 'everywhere', allowed: true, problem });
  const app = {
    format: (key: string) => key,
    workspace: { task: 2 as number | null, toTerminal: () => done.push('terminal') },
    quicks: { port: { list: async () => [quick('dev', 'npm ci\nnpm run dev\n'), quick('レビュー', '見て', 'x.start'), quick('.commands.toml', '', '', { key: 'error-quick-file' })] }, start: async (task: number, name: string) => void done.push(`${task} ${name}`) },
    settings: { shortcuts: async () => [{ id: 'quick.dev', keys: '⌘J' }] },
    plugins: { starters: [{ command: 'x.start', title: 'X', icon: 'icon' }] },
  };
  const source = quickItems(app as unknown as AppContext);
  const all = await source.load!();
  assert.deepEqual(all.map(({ label, detail, icon, keys }) => [label, detail, icon, keys]), [
    ['dev', 'npm ci', 'play', '⌘J'],
    ['レビュー', '見て', { image: 'icon' }, undefined],
    ['.commands.toml', '', 'circle-alert', undefined],
  ]);
  await all[0].run!();
  assert.deepEqual(done, ['terminal', '2 dev']);
  app.workspace.task = null;
  assert.deepEqual(await source.load!(), []);
});
