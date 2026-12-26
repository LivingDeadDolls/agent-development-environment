import assert from 'node:assert/strict';
import { after, test } from 'node:test';
import { fileURLToPath } from 'node:url';
import { createServer } from 'vite';
import type { Panel } from '../domain/layout.ts';

const vite = await createServer({ root: fileURLToPath(new URL('../..', import.meta.url)), cacheDir: 'node_modules/.vite-panel-test', server: { middlewareMode: true, ws: false }, appType: 'custom', logLevel: 'error' });
after(() => vite.close());
const { SidePanel } = await vite.ssrLoadModule('/src/app/panel.svelte.ts');

test('保存できなければ中身に失敗を返し、その後の幅や別の中身の保存に失敗した値を混ぜない', async () => {
  const first = Promise.withResolvers<void>();
  const asked: Panel[] = [];
  const failure = { key: 'error-store-full', args: {} };
  const panel = new SidePanel({
    panel: async () => ({ open: true, width: 300, view: 'x', data: { x: 1 } }),
    setPanel: async (value: Panel) => {
      asked.push(value);
      if (asked.length === 1) return first.promise;
      if (asked.length === 2) throw failure;
    },
  });
  await panel.load();
  const failed = panel.keep('x', 2);
  panel.resize(440, true);
  const next = panel.keep('y', 3);
  assert.deepEqual([panel.width, panel.data('x')], [440, 1]);
  await Promise.resolve();
  assert.equal(asked.length, 1, '前の保存を追い越さない');
  first.reject(failure);
  await assert.rejects(failed, failure);
  await next;
  assert.deepEqual(asked.map(({ width, data }) => [width, data]), [[300, { x: 2 }], [440, { x: 1 }], [440, { x: 1, y: 3 }]]);
  assert.deepEqual([panel.data('x'), panel.data('y')], [1, 3]);
});

test('保存できた中身は、その間に選んだ表示先と両方残し、古い読み込みの返事でも戻さない', async () => {
  const read = Promise.withResolvers<Panel>();
  const asked: Panel[] = [];
  const panel = new SidePanel({ panel: () => read.promise, setPanel: async (value: Panel) => void asked.push(value) });
  const loading = panel.load();
  const saving = panel.keep('x', 1);
  panel.show('y');
  await saving;
  read.resolve({ open: false, width: 300, view: '', data: {} });
  await loading;
  assert.deepEqual([panel.open, panel.view, panel.data('x')], [true, 'y', 1]);
  assert.deepEqual(asked.at(-1), { open: true, width: 300, view: 'y', data: { x: 1 } });
});
