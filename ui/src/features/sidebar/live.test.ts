import assert from 'node:assert/strict';
import { after, test } from 'node:test';
import { fileURLToPath } from 'node:url';
import { createServer } from 'vite';
import type { Active } from '../../domain/layout.ts';
import { FIRST_VIEW, type CardItem, type Task } from '../../domain/workspace.ts';

// ほかのテストと同時に動くので、キャッシュを分ける
const vite = await createServer({ root: fileURLToPath(new URL('../../..', import.meta.url)), cacheDir: 'node_modules/.vite-live-test', server: { middlewareMode: true, ws: false }, appType: 'custom', logLevel: 'error' });
after(() => vite.close());

const one = (task: number, pane: number, more: Partial<Active> = {}): Active => ({ task, pane, command: null, agent: null, title: null, status: null, message: null, since: null, ...more });
const task = (id: number, unread = false) => ({ id, unread }) as Task;

/** 開いているのは 1。items は、カードに出すもの */
async function start(active: Active[], items: CardItem[] = []) {
  const { Live } = await vite.ssrLoadModule('/src/features/sidebar/live.svelte.ts');
  const asked: string[] = [];
  const now = { ...FIRST_VIEW, items };
  const workspace = {
    task: 1,
    view: { now },
    taskBranches: async () => (asked.push('branches'), [[2, 'fix/a']]),
    ports: async () => (asked.push('ports'), [{ task: 2, pane: 1, pid: 9, port: 3000, program: 'node' }]),
  };
  const plugins = {
    all: [{ id: 'x', name: 'X', icon: 'x.png' }],
    carding: [{ id: 'x', cards: { every: 60 } }, { id: 'broken', cards: { every: 60 } }],
    iconOf: (command: string | null) => (command === 'claude' ? 'claude.png' : null),
    port: { cards: async (id: string) => (asked.push(`cards ${id}`), id === 'x' ? [{ task: 2, text: '#1' }] : Promise.reject(new Error('no network'))) },
  };
  const live = new Live({ active: async () => active }, workspace, plugins);
  await live.look();
  return { live, asked, now };
}

test('印は、利用者を待っているものから。開いているタスクの完了は、タブの側だけに出す', async () => {
  const { live } = await start([one(1, 1, { status: 'done' }), one(2, 1, { status: 'working' }), one(2, 2, { status: 'blocked' }), one(3, 1, { status: 'done' }), one(4, 1, { status: 'error' }), one(5, 1, { status: 'working' })]);
  assert.deepEqual([1, 2, 3].map((id) => live.statusOf([id])), [null, 'blocked', 'done']);
  assert.equal(live.statusOf([3, 5]), 'working');
  assert.deepEqual([1, 2, 3, 4].map((id) => live.isNew(task(id))), [false, false, true, true]);
  // 確認待ち、エラー、完了か未読、作業中、ほか
  assert.deepEqual([2, 4, 3, 5, 1].map((id) => live.urgency(task(id))), [0, 1, 2, 3, 4]);
  assert.equal(live.urgency(task(5, true)), 2);
});

test('エージェントの行には、状態を知らせるものと、プラグインが受け持つものが出る。会話は、相手の名前と絵で出す', async () => {
  const { live } = await start([one(2, 1, { command: 'npm' }), one(2, 2, { command: 'claude' }), one(2, 3, { command: 'mine', status: 'working' }), one(2, 4, { agent: 'x' })]);
  assert.deepEqual(live.agentsOf(2).map(({ pane }: Active) => pane), [2, 3, 4]);
  assert.deepEqual(live.agentsOf(2).map(live.iconOf), ['claude.png', null, 'x.png']);
  assert.deepEqual(live.programsOf([2]), ['npm', 'claude', 'mine', 'X']);
  assert.deepEqual([live.isRunning(task(2)), live.isRunning(task(3))], [true, false]);
});

test('ブランチとポートとプラグインの札は、出すときだけ調べる', async () => {
  const quiet = await start([]);
  await quiet.live.lookSlowly();
  assert.deepEqual([quiet.asked, quiet.live.branchOf(2)], [[], undefined]);
  // 1 つを詳しく見ている間は、カードに出さなくても調べる
  quiet.live.detailed = true;
  await quiet.live.lookSlowly();
  await quiet.live.lookSlowly();
  assert.deepEqual([quiet.asked, quiet.live.branchOf(2), quiet.live.portsOf(2).length], [['branches', 'ports'], 'fix/a', 1], '続けては調べない');

  const { live, asked, now } = await start([], ['plugins', 'branch']);
  await live.lookSlowly();
  await live.look();
  // 1 つが失敗しても、ほかは出る。決めた間隔より早くは聞かない
  assert.deepEqual([asked, live.cardsOf(2)], [['cards x', 'cards broken', 'branches'], [{ task: 2, text: '#1' }]]);
  now.compact = true;
  await live.lookSlowly();
  assert.deepEqual([asked.length, live.branchOf(2)], [3, undefined], '詰めた形では出さない');
});
