import assert from 'node:assert/strict';
import { after, test } from 'node:test';
import { clearMocks, mockIPC } from '@tauri-apps/api/mocks';
import { tauriPlugins } from './plugins.ts';

Object.assign(globalThis, { window: {} });
after(clearMocks);

test('設定セットの保存を待つ間に別のプロジェクトで元に戻しても、それぞれの対象に 1 回ずつ頼む', async () => {
  const saved = Promise.withResolvers<void>();
  const asked: unknown[] = [];
  mockIPC((command, args) => {
    asked.push([command, args]);
    return saved.promise;
  });
  const values = { word: 'hey', loud: true };
  const group = { id: 'both', title: '', detail: '', keys: ['word', 'loud'], sets: [{ title: '', detail: '', values }] };
  const first = tauriPlugins.setGroup('hi', group, 0, 1);
  const second = tauriPlugins.setGroup('hi', group, null, 2);
  saved.resolve();
  await Promise.all([first, second]);
  assert.deepEqual(asked, [
    ['set_plugin_group', { plugin: 'hi', group: 'both', values: { word: 'hey', loud: true }, project: 1 }],
    ['set_plugin_group', { plugin: 'hi', group: 'both', values: { word: null, loud: null }, project: 2 }],
  ]);
});
