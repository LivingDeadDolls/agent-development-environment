import assert from 'node:assert/strict';
import { test } from 'node:test';
import { fileURLToPath } from 'node:url';
import { createServer } from 'vite';
import type { AppContext } from '../../app/context.ts';
import type { Found, Source } from '../../app/sources.ts';
import type { Opened } from '../../domain/layout.ts';
import { operations } from './operations.ts';
import { projects, tabs, tasks } from './places.ts';

const front = { command: null, title: null, label: null, status: null, message: null };
const tab = (task: number, id: number, more: object = {}, kind = 'terminal', used = false): Opened => ({ task, pane: { id, kind, number: id }, used, front: { ...front, ...more } });
const done: string[] = [];
const shortcut = (id: string, title: string | object, keys: string | null = null) => ({ id, group: { key: id === 'settings' ? 'app-name' : 'menu-file' }, title, keys, changed: false, problem: null });
const fork = { plugin: 'x', command: 'fork', title: '分岐', icon: null, picks: null };
const app = {
  format: (key: string, args: Record<string, unknown> = {}) => [key, ...Object.values(args)].join(':'),
  workspace: {
    task: 2 as number | null,
    show(task: number) { this.task = task; },
    recent: [2, 3],
    images: { 7: 'image' },
    board: {
      projects: [{ id: 7, name: 'web', path: '/w/web' }, { id: 8, name: 'cli', path: '/w/cli' }],
      tasks: [{ id: 1, project: 7, title: 'a', folder: null }, { id: 2, project: 7, title: 'b', folder: '/w/web.worktrees/fix-b' }, { id: 3, project: 8, title: 'c', folder: null }],
    },
    toTerminal: () => done.push('terminal'),
    labelOf: (task: number) => (task === 3 ? '#7' : ''),
  },
  layouts: {
    active: async () => [{ task: 1, status: 'done' }, { task: 1, status: 'blocked' }, { task: 2, status: null }],
    tabs: async () => [tab(1, 1), tab(1, 2, { command: 'vim' }), tab(2, 1, {}, 'terminal', true), tab(2, 2, { command: 'agent', title: '調査', label: '仕事', status: 'done' }), tab(3, 1, { command: 'agent', status: 'blocked' }), tab(3, 2, {}, 'x.page')],
    addGroup: async () => ({ groups: [{ id: 1, focused: 1 }, { id: 9, focused: 5 }], active: 9 }),
  },
  settings: { shortcuts: async () => [shortcut('settings', { key: 'menu-settings' }, '⌘,'), shortcut('palette', ''), shortcut('tab-1', ''), shortcut('tab-last', { key: 'menu-tab-last' }), shortcut('x.start', 'はじめる', '⌃S')] },
  plugins: {
    all: [{ id: 'x', name: 'X' }],
    openers: [{ plugin: 'x', command: 'start', title: 'X をはじめる', icon: 'i', picks: null }, { plugin: 'x', command: 'pick', title: '選ぶ', icon: null, picks: [{ value: '', title: '', selected: false }, { value: 'v', title: 'V', selected: true }] }],
    pages: [{ kind: 'x.page', title: 'ページ', icon: null, menu: 'tab-new' }, { kind: 'x.other', title: '', icon: null, menu: null }],
    actionsOf: (command: string | null) => (command === 'agent' ? [fork] : []),
    iconOf: (command: string | null) => (command === 'agent' ? 'icon' : null),
    agentName: (command: string | null) => (command === 'agent' ? 'Agent' : null),
    port: { run: async (...args: unknown[]) => void done.push(args.join(' ')) },
  },
  host: { showTab: async (tab: string) => void done.push(tab), act: (id: string) => done.push(id) },
};
const context = app as unknown as AppContext;
const kindOf = ({ kind }: { kind: string }) => ({ icon: 'terminal' as const, title: ({ title, command, number }: { title: string | null; command: string | null; number: number }) => `${title ?? command ?? kind} ${number}` });
const load = async (source: Source) => (await source.load!()) as Found[];
const labels = (found: Found[]) => found.map(({ label }) => label);

test('タスクは、最近開いた順。打つ前は、開いているものを除く', async () => {
  const source = tasks(context);
  const all = await load(source);
  assert.deepEqual([labels(all), labels(source.first!(all))], [['b', 'c', 'a'], ['c', 'a']]);
  assert.deepEqual([all[0].words, all[0].detail, all[2].status?.status, all[0].status], ['fix-b', 'web', 'blocked', null]);
  assert.deepEqual([all[0].icon, all[1].icon], [{ project: 'web', image: 'image' }, { project: 'cli', image: null }]);
  await all[1].run!();
  assert.deepEqual([app.workspace.task, done.splice(0)], [3, ['terminal']]);
  app.workspace.task = 2;
  assert.deepEqual((await load(projects(context))).map(({ label, detail }) => [label, detail]), [['web', '/w/web'], ['cli', '/w/cli']]);
});

test('パレットを開いた後で消えたタスクやプロジェクトを選んでも、元のタスクのまま', async (t) => {
  const vite = await createServer({ root: fileURLToPath(new URL('../../..', import.meta.url)), cacheDir: 'node_modules/.vite-places-test', server: { middlewareMode: true, ws: false }, appType: 'custom', logLevel: 'error' });
  t.after(() => vite.close());
  const { Workspace } = await vite.ssrLoadModule('/src/app/workspace.svelte.ts');
  const opened: number[] = [];
  const workspace = new Workspace({ board: async () => board, view: async () => null, openTask: async (task: number) => void opened.push(task) });
  workspace.toTerminal = () => done.push('terminal');
  let board = { ...app.workspace.board, opened: 2 };
  await workspace.load();
  const ctx = { ...context, workspace };
  const task = (await load(tasks(ctx))).find(({ id }) => id === '3')!;
  const project = (await load(projects(ctx))).find(({ id }) => id === '8')!;
  board = { ...board, tasks: board.tasks.filter(({ id }) => id !== 3), projects: board.projects.filter(({ id }) => id !== 8) };
  await workspace.reload();
  await task.run!();
  await project.run!();
  assert.deepEqual([workspace.task, workspace.project, opened, done.splice(0)], [2, 7, [], []]);
});

test('パレットでは開いているタスクのエラーも出す。状態を読めなくても、同名のプロジェクトを見分けて選べる', async () => {
  const projects = [{ id: 7, name: 'web', path: '/one/web' }, { id: 8, name: 'web', path: '/two/web' }];
  const workspace = { ...app.workspace, board: { ...app.workspace.board, projects } };
  const layouts = { ...app.layouts, active: async () => [{ task: 2, status: 'error' }, { task: 2, status: 'working' }, { task: 3, status: 'done' }] };
  const source = tasks({ ...app, workspace, layouts } as unknown as AppContext);
  assert.deepEqual((await load(source)).map(({ status }) => status?.status), ['error', 'done', undefined]);
  layouts.active = async () => Promise.reject(new Error());
  assert.deepEqual((await load(source)).map(({ detail, status }) => [detail, status]), [['web (one/web)', null], ['web (two/web)', null], ['web (one/web)', null]]);
  // タスクの無いプロジェクトも、ほかの画面と同じように見分ける
  workspace.board = { ...workspace.board, projects: [...projects, { id: 9, name: 'web', path: '/new/one/web' }] };
  assert.deepEqual((await load(source)).map(({ detail }) => detail), ['web (/one/web)', 'web (two/web)', 'web (/one/web)']);
  workspace.board.tasks = workspace.board.tasks.slice(0, 1);
  assert.deepEqual((await load(source)).map(({ detail }) => detail), ['web (/one/web)']);
  workspace.board.tasks = [];
  assert.deepEqual(await load(source), []);
});

test('タブは、見分けの付くものだけ。打つ前は、利用者を待っているものから', async () => {
  const source = tabs(context, kindOf);
  const all = await load(source);
  assert.deepEqual(labels(all), ['vim 1', 'terminal 1', 'Agent 1', '#7 1', 'x.page 2']);
  assert.deepEqual(labels(source.first!(all)), ['#7 1', 'Agent 1']);
  assert.deepEqual([all[2].words, all[2].detail, all[2].icon], ['agent 仕事 調査', 'running-place:web:b', { image: 'icon' }]);
  await all[4].run!();
  assert.deepEqual(done.splice(0), ['terminal', '3.2']);
});

test('タブは元の順のまま、同じタスクで同名の、番号が小さいペインだけを数える', async () => {
  const page = tab(1, 7, { title: 'tool' }, 'x.page');
  page.pane.number = 3;
  const opened = [
    tab(1, 9, { command: 'tool' }),
    tab(3, 5, { command: 'tool' }),
    page,
    tab(1, 3, { command: 'other', title: 'tool' }),
    tab(1, 2, { title: 'tool' }), // 候補に出なくても、番号には数える
    tab(1, 8, { command: 'tool', title: '' }),
    tab(1, 6, { command: '' }),
  ];
  const source = tabs({ ...context, layouts: { ...context.layouts, tabs: async () => opened } }, kindOf);
  assert.deepEqual((await load(source)).map(({ id, label }) => [id, label]), [
    ['1.9', 'tool 4'], ['3.5', 'tool 1'], ['1.7', 'tool 2'], ['1.3', 'tool 2'], ['1.8', ' 8'], ['1.6', ' 6'],
  ]);
});

test('タブのタスクが消えていれば場所は空。中の状態が分からないときと、一覧が読めないときは区別する', async () => {
  const layouts = { ...context.layouts, tabs: async () => [tab(9, 3, { command: 'vim' }), tab(1, 4), tab(2, 5)] };
  const source = tabs({ ...context, layouts }, kindOf);
  assert.deepEqual((await load(source)).map(({ label, detail }) => [label, detail]), [['vim 1', 'running-place::'], ['terminal 5', 'running-place:web:b']]);
  const error = new Error();
  layouts.tabs = async () => Promise.reject(error);
  await assert.rejects(load(source), (e) => e === error);
});

test('操作は、メニューの表と、今のタブで使えるプラグインのコマンド', async () => {
  const source = operations(context);
  const all = await load(source);
  assert.deepEqual(all.map(({ id, detail, keys }) => [id, detail, keys]), [
    ['tab-last', undefined, null],
    ['settings', undefined, '⌘,'],
    ['x.start', undefined, '⌃S'],
    ['x.pick', 'X', undefined],
    ['x.page', undefined, undefined],
  ]);
  // プラグインのものは、印とアイコンで見分ける
  assert.deepEqual(all.map(({ badge, icon }) => [badge, icon]), [[undefined, 'command'], [undefined, 'command'], ['palette-plugin', { image: 'i' }], ['palette-plugin', 'plug'], ['palette-plugin', 'plug']]);
  for (const one of [all[0], all[2], all[4]]) await one.run!();
  assert.deepEqual(done.splice(0), ['tab-last', 'terminal', 'x start 2 ', 'terminal', '2.5']);
  const picks = await all[3].next!();
  assert.deepEqual(picks.map(({ label, icon }) => [label, icon]), [['settings-none', 'plug'], ['V', 'check']]);
  await picks[1].run!();
  assert.deepEqual(done.splice(0), ['terminal', 'x pick 2 v']);

  // 使っているタブで動いているものの、コマンド
  const before = app.layouts.tabs;
  app.layouts.tabs = async () => [tab(2, 2, { command: 'agent' }, 'terminal', true)];
  await (await load(source)).find(({ id }) => id === 'x.fork')!.run!();
  assert.deepEqual(done.splice(0), ['terminal', 'x fork 2 2.2']);
  app.layouts.tabs = before;
  app.workspace.task = null;
  assert.deepEqual((await load(source)).map(({ id }) => id), ['tab-last', 'settings'], 'タスクを開いていない');
});
