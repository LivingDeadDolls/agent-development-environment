import assert from 'node:assert/strict';
import { test } from 'node:test';
import { testServer } from '../../scripts/test-server.mjs';
import { labelOf, type Pane } from '../domain/layout.ts';

const vite = await testServer('workspace');
const { Workspace } = await vite.ssrLoadModule('/src/app/workspace.svelte.ts');
const { Tabs } = await vite.ssrLoadModule('/src/app/tabs.svelte.ts');

test('ターミナルを隠すと位置が残り、ペインやタスクを消すと忘れる', async () => {
  const workspace = new Workspace({ removeTask: async () => {} });
  workspace.board = { tasks: [{ id: 1 }, { id: 2 }], projects: [], opened: null };
  const old = workspace.terminalPosition(1, 2);
  workspace.terminalPosition(1, 1).reading = 11;
  workspace.terminalPosition(2, 1).reading = 21;
  workspace.forgetTerminal(1, 2);
  old.reading = 12; // ペインを消した後で画面を片付けた
  assert.equal(workspace.terminalPosition(1, 2).reading, 0);
  assert.equal(workspace.terminalPosition(1, 1).reading, 11);
  await workspace.removeTask(1, false, 'skip');
  assert.equal(workspace.terminalPosition(1, 1).reading, 0);
  assert.equal(workspace.terminalPosition(2, 1).reading, 21);
});

const settled = () => new Promise((resolve) => setTimeout(resolve));

test('選んでいるプロジェクトは、開いているタスクに付いていき、プロジェクトを選ぶか、タスクを消すと、元のフォルダを開く', async () => {
  const opened: number[] = [];
  let board = {
    opened: 3,
    projects: [1, 2].map((id) => ({ id, name: `${id}`, path: `/${id}` })),
    tasks: [
      { id: 3, project: 1, title: 'a' },
      { id: 4, project: 2, title: 'b' },
    ],
  };
  const homes: number[] = [];
  const homeTask = async (project: number) => (homes.push(project), { id: 10 + project, project, title: '', home: true });
  const workspace = new Workspace({ homeTask, board: async () => board, view: async () => null, openTask: async (task: number) => void opened.push(task), removeTask: async () => {}, removeProject: async () => {} });
  assert.equal(workspace.project, null);
  await workspace.load();
  assert.deepEqual([workspace.task, workspace.project], [3, 1], '最後に開いていたタスク');
  workspace.project = 1;
  assert.deepEqual([workspace.task, workspace.project], [null, 1]);
  workspace.task = 4;
  assert.equal(workspace.project, 2);
  await settled();
  assert.deepEqual([workspace.task, homes], [4, [1]], '待つ間に開いたほうを、見せたままにする');
  workspace.project = 1;
  assert.deepEqual([workspace.task, workspace.project, workspace.home, homes], [11, 1, true, [1]], '2 回目からは、すぐに開く');
  opened.length = 0;
  workspace.task = 4;
  assert.deepEqual(opened, [4], '開いたタスクだけを覚える');
  workspace.show(9);
  assert.equal(workspace.task, 4, 'もう無いタスク');
  workspace.show(3);
  assert.deepEqual([workspace.task, workspace.project, opened], [3, 1, [4, 3]]);
  board = { ...board, tasks: board.tasks.map((t) => (t.id === 3 ? { ...t, project: 2 } : t)) };
  await workspace.reload();
  assert.deepEqual([workspace.task, workspace.project], [3, 2], '同じタスクの所属先が変わった');
  board = { ...board, tasks: board.tasks.filter(({ id }) => id !== 3) };
  await workspace.reload();
  await settled();
  assert.deepEqual([workspace.task, workspace.project], [12, 2], 'ほかで消された');
  workspace.project = 1;
  workspace.task = 4;
  await workspace.removeTask(4, false, 'run');
  assert.deepEqual([workspace.task, workspace.project], [12, 2]);
  await workspace.removeProject(2);
  assert.equal(workspace.project, null);
});

test('作ったタスクは、返事より先に一覧を読み直しても 1 つだけ並び、書きかけは、作れたときだけ消える', async () => {
  const making = { plan: { place: { kind: 'new', branch: '', base: '' }, launch: null }, step: null, error: null };
  const task = { id: 3, project: 1, title: 'a', folder: null, making };
  const board = { opened: null, projects: [{ id: 1, name: '1', path: '/1' }], tasks: [] as object[] };
  let refused = true;
  const workspace = new Workspace({
    board: async () => board,
    openTask: async () => {},
    addTask: async () => {
      if (refused) throw { key: 'error-worktree-base' };
      board.tasks = [{ ...task, making: { ...making, step: 'fetch' } }];
      await workspace.reload();
      return task;
    },
  });
  workspace.draft.title = 'a';
  await assert.rejects(workspace.addTask(1, 'a', making.plan));
  assert.equal(workspace.draft.title, 'a');
  refused = false;
  assert.equal(await workspace.addTask(1, 'a', making.plan), 3);
  assert.deepEqual([workspace.board.tasks.length, workspace.draft.title, workspace.added], [1, '', { project: 1 }]);
  assert.equal(workspace.making, null, 'まだ開いていない');
  workspace.task = 3;
  assert.equal(workspace.making.step, 'fetch', '後から届いた返事で、進み具合を戻さない');
  // 一覧を読み直す前でも、止まっているようには見せない
  const early = new Workspace({ openTask: async () => {}, addTask: async () => structuredClone(task) });
  early.task = await early.addTask(1, 'a', making.plan);
  assert.equal(early.making.step, 'fetch');
});

test('worktree を作るとき、取得とコピーの両方が失敗したら、両方の警告を出す', async () => {
  for (const stale of [false, true]) for (const incomplete of [false, true]) {
    const workspace = new Workspace({});
    workspace.made(stale, incomplete);
    const shown = [workspace.error?.key, workspace.error?.also?.key].filter(Boolean);
    assert.deepEqual(shown, [stale && 'task-worktree-stale', incomplete && 'task-worktree-incomplete'].filter(Boolean));
  }
});

test('プロジェクトの画像は、選び直すと読み直し、待つ間に変わっていたら、後のほうを出す', async () => {
  const board = (icon: string | null) => ({ opened: null, projects: [{ id: 1, name: 'a', path: '/a', folder_name: 'a', icon }], tasks: [] });
  let [chosen, asked]: [object | null, number] = [null, 0];
  const workspace = new Workspace({ projectImage: async () => `image ${++asked}`, chooseProjectIcon: async () => chosen, resetProjectIcon: async () => board(null) });
  await workspace.chooseProjectIcon(1);
  assert.deepEqual([asked, workspace.board.projects], [0, []], '選ばずに閉じた');
  chosen = board('/a.png');
  await workspace.chooseProjectIcon(1);
  await workspace.chooseProjectIcon(1);
  assert.deepEqual([workspace.images, workspace.board], [{ 1: 'image 2' }, chosen], '同じファイルでも、中身は変わっていることがある');
  await workspace.resetProjectIcon(1);
  assert.deepEqual([workspace.images, workspace.board], [{ 1: 'image 3' }, board(null)]);

  const answers: ((image: string) => void)[] = [];
  const slow = new Workspace({ projectImage: () => new Promise((resolve) => answers.push(resolve)) });
  const loads = [slow.loadImage(1), slow.loadImage(1)];
  answers[1]('new');
  answers[0]('old');
  await Promise.all(loads);
  assert.deepEqual(slow.images, { 1: 'new' });
});

test('前後のタブは、使っているペインを一度だけ調べ、分割も含めて端から端へ移る', async (t) => {
  const pane = (id: number) => ({ pane: { id, kind: 'x', number: id } });
  const split = { split: { id: 9, direction: 'right', ratio: 0.5, children: [pane(3), pane(1)] } };
  const groups = [{ id: 10, root: split, focused: 3 }, { id: 11, root: pane(2), focused: 2 }];
  const tabs = new Tabs(1, {}, assert.fail, () => false);
  const front = t.mock.getter(tabs, 'front');
  const focus = t.mock.method(tabs, 'focus', async () => {});
  tabs.layout = { groups, active: 11 };
  await tabs.step(1);
  assert.equal(front.mock.callCount(), 1);
  tabs.layout = { groups, active: 10 };
  await tabs.step(-1);
  await tabs.step(1);
  assert.deepEqual(focus.mock.calls.map((call) => call.arguments[0]), [3, 2, 1]);
});

test('ペインに覚えさせられなければ、画面に出してから、頼んだほうにも返す', async () => {
  const layout = { groups: [], active: null };
  const failed: unknown[] = [];
  const setPaneData = async (_task: number, _pane: number, data: unknown) => (data === 'large' ? Promise.reject({ key: 'error-tab-data' }) : layout);
  const tabs = new Tabs(1, { setPaneData, layout: async () => layout }, (error: unknown) => failed.push(error), () => true);
  await tabs.setData(1, 'small');
  await assert.rejects(tabs.setData(1, 'large'), { key: 'error-tab-data' });
  assert.deepEqual(failed, [{ key: 'error-tab-data' }]);
  await tabs.setData(1, 'small');
});

test('その他を閉じるは、選んだペインだけを残し、何かが動いていれば先に確かめる', async () => {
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
  let [busy, confirm] = [true, true];
  const tried: number[][] = [];
  const port = {
    layout: async () => layout,
    panesBusy: async () => busy,
    closePanesTogether: async (_: number, ids: number[]) => (tried.push(ids), null),
    closePane: async (_: number, id: number) => void closed.push(id),
  };
  const tabs = new Tabs(1, port, assert.fail, () => confirm, () => true);
  await tabs.load();
  await tabs.closeOthers(pane(2).pane);
  layout.groups.push({ id: 12, root: pane(4), focused: 4 });
  await tabs.load();
  assert.deepEqual([closed, tabs.closing.panes.map(({ id }: { id: number }) => id), tabs.closing.others], [[], [1, 3], true]);
  assert.deepEqual(tried, []);
  await tabs.closeAsked();
  assert.deepEqual(tried, [[1, 3]]);
  assert.deepEqual(closed, [1, 3], '確かめている間に開いたものは残す');
  layout.groups.pop();
  await tabs.load();
  busy = false;
  await tabs.closeOthers(pane(3).pane);
  assert.deepEqual(closed, [1, 3, 1, 2]);
  [busy, confirm] = [true, false];
  await tabs.closePane(pane(3).pane);
  assert.deepEqual(closed, [1, 3, 1, 2, 3], '設定で、確かめずに閉じる');
  assert.deepEqual(tried, [[1, 3], [1, 2]]);
});

test('グループをまとめて閉じる。保存できなければ個別には閉じず、読み直して次の操作に進む', async () => {
  const group = { id: 10, root: { split: { id: 9, direction: 'right', ratio: 0.5, children: [3, 1].map((id) => ({ pane: { id, kind: 'x', number: id } })) } }, focused: 1 };
  const layout = { groups: [group], active: 10 };
  const empty = { groups: [], active: null };
  const calls: unknown[] = [];
  const port = {
    layout: async () => (calls.push('load'), layout),
    closePanesTogether: async (task: number, ids: number[]) => {
      calls.push([task, ids]);
      if (calls.length === 1) throw { key: 'error-store-full' };
      return empty;
    },
  };
  const tabs = new Tabs(4, port, (error: unknown) => calls.push(error), () => false, () => true);
  await Promise.all([tabs.closeGroup(group), tabs.closeGroup(group)]);
  assert.deepEqual(calls, [[4, [3, 1]], { key: 'error-store-full' }, 'load', [4, [3, 1]]]);
  assert.equal(tabs.layout, empty);
});

test('設定は、変えた項目だけを渡し、読めない間は今の設定のままにする', async () => {
  const { Settings } = await vite.ssrLoadModule('/src/app/settings.svelte.ts');
  const config = (zoom: number, theme = 'system') => ({ appearance: { zoom, theme } });
  let loaded: object = { config: config(100), error: null };
  const changed: object[] = [];
  const settings = new Settings({ load: async () => loaded, change: async (change: object) => (changed.push(change), config(150, 'dark')), open: async () => Promise.reject({ key: 'error-link' }) });
  await settings.load();
  loaded = { config: config(150), error: null };
  await settings.reload();
  assert.deepEqual(settings.config, config(150));
  await settings.set('appearance', { theme: 'dark' });
  assert.deepEqual([changed, settings.config], [[{ appearance: { theme: 'dark' } }], config(150, 'dark')]);
  loaded = { config: config(100), error: { key: 'error-settings' } };
  await settings.reload();
  assert.deepEqual([settings.config, settings.error.key], [config(150, 'dark'), 'error-settings']);
  await settings.open();
  assert.equal(settings.error.key, 'error-link', '失敗しても、続きを受け付ける');
});

test('タブの題や並びが変わっても、同名の番号は自分より小さい番号だけを数える', async (t) => {
  Object.assign(globalThis, { document: { hidden: false } });
  t.after(() => Reflect.deleteProperty(globalThis, 'document'));
  const pane = (id: number, number: number, kind = 'terminal') => ({ id, number, kind });
  const [a, b, c, d, e] = [pane(1, 9), pane(2, 3), pane(3, 3, 'other'), pane(4, 5), pane(5, 8)];
  const front = (command: string | null, title: string | null = null) => ({ command, title, label: null, status: null, message: null });
  const fronts = [front('run'), front('edit', 'run'), front('view', 'run'), front('run', ''), front(null)];
  let connected = true;
  const paneFronts = async (_: number, ids: number[]) => {
    if (!connected) throw new Error();
    return ids.map((id) => fronts[id - 1]);
  };
  const tabs = new Tabs(1, { paneFronts }, assert.fail, () => false, () => false);
  const refresh = async () => {
    const stop = tabs.watchFronts();
    stop();
    await new Promise((done) => setImmediate(done));
  };
  const group = (pane: Pane) => ({ id: pane.id, focused: pane.id, root: { pane } });
  const check = (panes: Pane[], ...old: Pane[]) => {
    const base = ({ id, number }: Pane) => ({ number, command: fronts[id - 1].command, title: fronts[id - 1].title });
    for (const one of [...panes, ...old]) assert.deepEqual(tabs.label(one), labelOf(base(one), panes.map(base)));
  };
  tabs.layout = { active: 1, groups: [a, b, c, d, e].map(group) };
  assert.equal(tabs.label(a).number, 9);
  await refresh();
  check([a, b, c, d, e]);
  assert.deepEqual([a, b, c, d, e].map((one) => tabs.label(one).number), [3, 1, 1, 5, 8]);

  const split = { id: 6, focused: c.id, root: { split: { id: 7, direction: 'right', ratio: 0.5, children: [{ pane: c }, { pane: a }] } } };
  tabs.layout = { active: 6, groups: [group(e), split] };
  check([e, c, a], b, { ...a, number: 2 });
  connected = false;
  await refresh();
  check([e, c, a], b);
  connected = true;
  fronts[2] = front('view', 'edit');
  tabs.layout = { active: 6, groups: [split, group(b), group(e)] };
  await refresh();
  check([c, a, b, e]);
});
