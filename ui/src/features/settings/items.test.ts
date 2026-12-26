import assert from 'node:assert/strict';
import { test } from 'node:test';
import type { AppContext } from '../../app/context.ts';
import type { Plugin } from '../../domain/plugin.ts';
import { find } from '../../domain/search.ts';
import { itemsOf, settingItems, shortcutItems, type Place } from './items.ts';

const format = (key: string) => key;
const plugin = {
  id: 'sample',
  name: 'Sample',
  enabled: true,
  settings: [{ key: 'choice', title: 'Choice', page: 'list', project: true }],
  setting_groups: [],
} as Plugin;

test('子ページを持つ設定は全体なら子ページへ、プロジェクトで変えられるならその行へ移る', async () => {
  const target = { page: 'plugins', plugin: 'sample', subpage: 'list' };
  const place = (scope: number | null) => itemsOf(format, [plugin], 3, scope).find(({ label }) => label === 'Choice')!.place;
  assert.deepEqual(place(null), target);
  assert.deepEqual(place(3), { page: 'plugins', project: 3, items: ['sample.choice'] });
  const shared = { ...plugin, settings: [{ ...plugin.settings[0], project: false }] };
  assert.deepEqual(itemsOf(format, [shared], 3, 3).find(({ label }) => label === 'Choice')!.place, target);
  const shown: Place[] = [];
  const app = { plugins: { all: [plugin] }, workspace: { project: 3 }, format } as unknown as AppContext;
  const items = await settingItems(app, (place) => shown.push(place)).load!();
  await items.find(({ label }) => label === 'Choice')!.run!();
  assert.deepEqual(shown, [target]);
});

test('標準の項目や設定と同じ名前のプラグインがあっても、見つかった行の id が重ならない', () => {
  const disabled = (id: string) => ({ ...plugin, id, enabled: false });
  const items = itemsOf(format, [plugin, disabled('settings-file'), disabled('sample.choice')], null);
  for (const word of ['settings-file', 'sample.choice']) {
    const matches = find(items, word);
    assert.equal(matches.length, 2);
    assert.equal(new Set(matches.map(({ id }) => id)).size, matches.length);
  }
});

test('ショートカットの検索は、今の言語と有効なコマンドに従う', () => {
  const action = { id: 'next-tab', group: { key: 'menu-view' }, title: { key: 'menu-next' }, keys: null, changed: false, problem: null };
  const extra = { ...action, id: 'sample.start', group: 'Sample', title: 'Start' };
  const labels = (language: string, enabled: boolean) =>
    shortcutItems((key, args) => args ? `${args.page}/${args.part}` : `${language}-${key}`, enabled ? [action, extra] : [action]).map(({ label, detail }) => [label, detail]);
  assert.deepEqual(labels('ja', true), [['ja-menu-next', 'ja-settings-page-shortcuts/ja-menu-view'], ['Start', 'ja-settings-page-shortcuts/Sample']]);
  assert.deepEqual(labels('en', false), [['en-menu-next', 'en-settings-page-shortcuts/en-menu-view']]);
});
