import assert from 'node:assert/strict';
import { test } from 'node:test';
import { testServer } from '../../scripts/test-server.mjs';

const vite = await testServer('plugins');

test('メニューの選択肢は、重ねて聞かず、最後に頼まれたプロジェクトのものになる', async () => {
  const { Plugins } = await vite.ssrLoadModule('/src/app/plugins.svelte.ts');
  let [running, most] = [0, 0];
  const asked: (number | null)[] = [];
  const plugin = { id: 'x', enabled: true, problem: null, icon: null, programs: [], commands: [{ id: 'pick', title: '', menu: 'tab-new', choices: 'who' }] };
  const choices = async (_: string, __: string, project: number | null) => {
    asked.push(project);
    most = Math.max(most, ++running);
    await new Promise((done) => setTimeout(done, 5));
    running--;
    return [String(project), 'other'].map((value) => ({ value, title: '', label: null, meter: null, selected: false }));
  };
  const plugins = new Plugins({ list: async () => [plugin], choices });
  await plugins.load();
  await Promise.all([1, 2, 3].map((project) => plugins.askPicks(project)));
  assert.deepEqual([asked, most, plugins.openers[0].picks[0].value], [[1, 3], 1, '3']);
  await plugins.askPicks(null);
  assert.equal(plugins.openers[0].picks[0].value, 'null');
});
