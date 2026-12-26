// shots.mjs が開くページの中身。core の代わりに決まったデータを渡して、場面を 1 つ描く。
// 画面や状態を足したら、ここと shots.mjs の SCENES に場面を足す。
import { mount } from 'svelte';
import App from '/src/App.svelte';
import '/src/app.css';
import { ChangeStore } from '/src/app/changes.svelte.ts';
import { DiffStore } from '/src/app/diffs.svelte.ts';
import { Documents } from '/src/app/documents.svelte.ts';
import { Files } from '/src/app/files.svelte.ts';
import { SidePanel } from '/src/app/panel.svelte.ts';
import { ReviewStore } from '/src/app/reviews.svelte.ts';
import { Searches } from '/src/app/search.svelte.ts';
import { Workspace } from '/src/app/workspace.svelte.ts';
import { createFormat } from '/src/domain/translate.ts';

const { scene, locale, messages } = window.shot;
// 押す所は、文字ではなくキーで探す（どの言語でも撮れるように）
const t = createFormat({ locale, source: messages });
document.documentElement.lang = locale;
/** プラグインは、文言の表を使わず、自分の中に言語ごとの文を持つ */
const own = (ja, en) => (locale === 'ja' ? ja : en);
const wait = (ms) => new Promise((resolve) => setTimeout(resolve, ms));

const board = {
  projects: [
    { id: 1, name: 'web-app', path: '/work/web-app', folder_name: 'web-app', icon: '/work/web-app/docs/logo.svg' },
    { id: 2, name: '日本語 フォルダ', path: '/work/japanese', folder_name: 'japanese', icon: null },
  ],
  tasks: [
    { id: 1, project: 1, title: 'ログインを直す', folder: null },
    { id: 2, project: 1, title: 'とても長い名前のタスクは、末尾が省略されるはずです', folder: null },
    { id: 3, project: 2, title: 'second', folder: '/work/japanese.worktrees/second' },
  ].map((task) => ({ ...task, making: null, pinned: false, archived: null, label: '' })),
};
// 用意の途中のタスクと、止まったタスク
if (scene.startsWith('making')) {
  const plan = { place: { kind: 'new', branch: '', base: '' }, namer: 'claude', launch: { command: 'claude.start', prompt: '' } };
  const making = scene === 'making' ? { plan, step: 'create', error: null } : { plan, step: null, error: { key: 'error-worktree-failed' } };
  board.tasks[0] = { ...board.tasks[0], making };
}
// ピン留めしたものと、アーカイブしたもの
if (['arranged', 'archived'].includes(scene)) {
  board.tasks[2].pinned = true;
  const more = ['検索を速くする', '依存を上げる', 'CSV を出す'].map((title, i) => ({ id: i + 4, project: 1 + (i % 2), title, folder: null, making: null, pinned: false, archived: 100 - i }));
  board.tasks.push(...more, { id: 7, project: 1, title: 'とても長い名前のピン留めは、末尾が切れるはずです', folder: null, making: null, pinned: true, archived: null });
}
const drawing = (svg) => `data:image/svg+xml,${encodeURIComponent(svg)}`;
const workspace = new Workspace({
  // 1 つ目は、周りに透明の余白があるもの。2 つ目は無く、settings-project-named のときだけ縦長のもの
  projectImage: async (id) => {
    if (id === 1) return drawing('<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10"><rect x="1" y="1" width="8" height="8" rx="2" fill="teal"/><path fill="orange" d="M5 3h2v4H5z"/></svg>');
    return scene === 'settings-project-named' ? drawing('<svg xmlns="http://www.w3.org/2000/svg" width="10" height="20" viewBox="0 0 10 20"><path fill="teal" d="M0 0h10v10H0z"/><path fill="orange" d="M0 10h10v10H0z"/></svg>') : null;
  },
  openTask: async () => {},
  saveView: async () => {},
  changeTasks: async (ids, change) => ({ ...board, tasks: board.tasks.map((task) => (ids.includes(task.id) ? { ...task, ...change } : task)) }),
  canHaveWorktrees: async () => true,
  defaultBase: async () => 'origin/main',
  homeTask: async (project) => ({ id: 90 + project, project, title: '', folder: null, making: null, pinned: false, archived: null, home: true }),
  // 候補を開いたときは、取りに行っている途中
  fetchBranches: () => new Promise(() => {}),
  prepareWorktree: async () => {},
  branches: async () => [{ name: 'fix/login', remote: false, folder: '/work/web-app.worktrees/fix-login', task: 1 }, { name: 'main', remote: false, folder: '/work/web-app', task: null }, { name: 'origin/main', remote: true, folder: null, task: null }, { name: 'origin/feature/a-long-name-of-a-branch', remote: true, folder: null, task: null }],
  addTask: () => Promise.reject({ key: 'error-task-title-blank' }),
  removeTask: () => Promise.reject(scene === 'remove-refused' ? { key: 'error-cleanup-refused', args: { file: '.worktreecleanup', content: 'docker compose down --volumes\nrm -rf tmp/cache\n' } } : { key: 'error-cleanup-failed', args: { command: 'docker compose down', detail: 'Cannot connect to the Docker daemon.\nIs the docker daemon running?' } }),
});
if (scene === 'empty') workspace.error = { key: 'error-store-failed' };
else workspace.board = board;
// 前の版には view が無い
workspace.view?.change({ hidden: scene === 'hidden', folds: { archived: scene !== 'archived' } });

const terminals = {
  async open(...args) {
    const sink = args.at(-1);
    sink.redraw(new TextEncoder().encode('$ echo 日本語 \x1b[31mred \x1b[33myellow \x1b[37mwhite\x1b[m'), new Uint8Array(), () => {});
    // 前の版には lost が無い
    (sink.lost ?? sink.exit)();
    return { write() {}, resize() {}, detach() {} };
  },
};
const pane = (id) => ({ pane: { id, kind: 'terminal', number: id } });
const diff = () => ({ id: 109, root: { pane: { id: 9, kind: 'diff', number: 1, data: { scope: { kind: 'unstaged' } } } }, focused: 9 });
const single = (id) => ({ id: id + 100, root: pane(id), focused: id });
// 無効にしたプラグインのページ
const page = { split: { id: 95, direction: 'right', ratio: 0.5, children: [pane(1), { pane: { id: 2, kind: 'memo.main', number: 1 } }] } };
/** ターミナルと、ブラウザーのページ。ページは画面の下に敷くものなので、穴の所は、ここでは白くなる */
const web = (data) => ({ split: { id: 95, direction: 'right', ratio: 0.4, children: [pane(1), { pane: { id: 2, kind: 'browser', number: 1, data } }] } });
const split = { id: 100, root: { split: { id: 99, direction: 'right', ratio: 0.6, children: [pane(1), { split: { id: 98, direction: 'down', ratio: 0.5, children: [pane(3), pane(4)] } }] } }, focused: 1 };
const pair = { id: 97, root: { split: { id: 96, direction: 'right', ratio: 0.5, children: [pane(5), pane(6)] } }, focused: 5 };
const layout = {
  stopped: { groups: [single(1)], active: 101 },
  files: { groups: [single(1), single(2)], active: 101 },
  find: { groups: [single(1), single(2)], active: 101 },
  'quick-open': { groups: [single(1), single(2)], active: 101 },
  // 左にターミナル、右に開いたファイル
  file: { groups: [{ id: 100, root: { split: { id: 99, direction: 'right', ratio: 0.4, children: [pane(1), { pane: { id: 2, kind: 'file', number: 1, data: { path: 'src/greeting.ts', line: 4, turn: 1 } } }] } }, focused: 2 }, { id: 98, root: { pane: { id: 3, kind: 'file', number: 2, data: { path: 'README.md', preview: true } } }, focused: 3 }], active: 100 },
  split: { groups: [split, single(2), pair], active: 100 },
  symbols: { groups: [split, single(2), pair], active: 100 },
  theme: { groups: [split, single(2), pair], active: 100 },
  icons: { groups: [split, single(2), pair], active: 100 },
  status: { groups: [split, single(2), pair], active: 100 },
  heading: { groups: [single(3), single(2)], active: 103 },
  'heading-tip': { groups: [single(3), single(2)], active: 103 },
  'heading-name': { groups: [single(3), single(2)], active: 103 },
  background: { groups: [split, single(2), pair], active: 100 },
  zoom: { groups: [split, single(2)], active: 100 },
  'terminal-find': { groups: [split, single(2)], active: 100 },
  'terminal-menu': { groups: [split, single(2)], active: 100 },
  'tab-menu': { groups: [split, single(2)], active: 100 },
  'split-menu': { groups: [split, single(2)], active: 100 },
  'plugin-menu': { groups: [split, single(2)], active: 100 },
  'plugin-menu-more': { groups: [split, single(2)], active: 100 },
  'plugin-menu-picks': { groups: [split, single(2)], active: 100 },
  'tab-list': { groups: [single(2), split, pair, ...[7, 8, 9, 10, 11, 12].map(single)], active: 100 },
  page: { groups: [{ id: 100, root: page, focused: 1 }], active: 100 },
  browser: { groups: [{ id: 100, root: web({ url: 'http://localhost:3000/login', title: 'ログイン' }), focused: 2 }], active: 100 },
  'browser-new': { groups: [{ id: 100, root: web(), focused: 2 }], active: 100 },
  // 使っているのは、隣のターミナル
  'browser-idle': { groups: [{ id: 100, root: web({ url: 'http://localhost:3000/login', title: 'ログイン' }), focused: 1 }], active: 100 },
  'browser-new-idle': { groups: [{ id: 100, root: web(), focused: 1 }], active: 100 },
  'browser-notes': { groups: [{ id: 100, root: web({ url: 'http://localhost:3000/login', title: 'ログイン', notes: [{ id: 1, text: 'ボタンを大きくして、下に余白を付ける', kind: 'change', selector: '#go', label: 'button#go.primary' }, { id: 2, text: 'この色は、どの変数で決まる？', kind: 'ask', selector: 'h1', label: 'h1.title' }] }), focused: 2 }], active: 100 },
  'browser-ask': { groups: [{ id: 100, root: web({ url: 'http://localhost:3000/items', title: '一覧', asking: { question: 'confirm', site: 'localhost:3000', origin: 'http://localhost:3000', text: '3 件の項目を削除しますか？', usual: '' } }), focused: 2 }], active: 100 },
  'browser-menu': { groups: [{ id: 100, root: web({ url: 'http://localhost:3000/', title: 'はじめ' }), focused: 2 }], active: 100 },
  'browser-size': { groups: [{ id: 100, root: web({ url: 'http://localhost:3000/', title: 'はじめ', look: { size: [390, 844], mobile: true, scheme: 'dark' } }), focused: 2 }], active: 100 },
  'browser-problem': { groups: [{ id: 100, root: web({ url: 'http://localhost:3000/' }), focused: 2 }], active: 100 },
  changes: { groups: [single(1), diff()], active: 109 },
  'changes-split': { groups: [single(1), diff()], active: 109 },
  'changes-doing': { groups: [single(1), diff()], active: 109 },
  'changes-branch': { groups: [single(1)], active: 101 },
  'changes-discard': { groups: [single(1)], active: 101 },
  'changes-menu': { groups: [single(1)], active: 101 },
  'changes-replace-moved': { groups: [single(1)], active: 101 },
  'changes-notes': { groups: [single(1), diff()], active: 109 },
  project: { groups: [split, single(2)], active: 100 },
  'no-tabs': { groups: [], active: null },
  'close-tab': { groups: [split, single(2)], active: 100 },
  hidden: { groups: [split, single(2)], active: 100 },
  arranged: { groups: [single(1)], active: 101 },
  palette: { groups: [single(1)], active: 101 },
}[scene.split('-')[0] === 'palette' ? 'palette' : scene];
if (layout && scene !== 'project') workspace.task = 1;
if (['dialog', 'fold', 'project'].includes(scene)) workspace.project = 1;
if (scene.startsWith('making')) workspace.task = 1;
const running = [{ task: 1, pane: 2, number: 1, busy: true, command: 'claude' }, { task: 2, pane: 3, number: 2, busy: false, command: null }];
const commands = ['split', 'status', 'symbols', 'icons', 'theme'].includes(scene) || scene.startsWith('heading') ? { 3: 'claude', 4: 'vim', 5: 'claude' } : {};
const front = { command: null, title: null, label: null, info: null, name: null, run: null, status: null, message: null };
/** 探す画面に出すタブ */
const opened = [
  { task: 1, pane: pane(1).pane, used: true, front: { ...front, command: 'claude', title: 'ログイン後のリダイレクトを直して、試験を足す', status: 'working' } },
  { task: 2, pane: pane(1).pane, used: true, front: { ...front, command: 'vim' } },
  { task: 3, pane: pane(1).pane, used: true, front: { ...front, command: 'claude', title: '調査', status: 'blocked' } },
];
const statuses = ['status', 'symbols', 'theme'].includes(scene) || scene.startsWith('palette') ? [[1, 'working'], [2, 'blocked'], [3, 'done']] : scene === 'fold' ? [[1, 'blocked']] : [];
const active = [...statuses.map(([task, status]) => ({ task, pane: 1, command: 'claude', title: null, status, message: null })), ...(['arranged', 'archived'].includes(scene) ? [{ task: 1, pane: 1, command: 'claude', title: null, status: null, message: null }, { task: 7, pane: 1, command: 'claude', title: null, status: 'blocked', message: null }, { task: 4, pane: 1, command: 'npm', title: null, status: null, message: null }, { task: 4, pane: 2, command: 'claude', title: null, status: 'blocked', message: null }] : [])];
/** Claude Code が付けた情報 */
const seconds = Date.now() / 1000;
const info = (name, model, used, ...limits) => JSON.stringify({
  name,
  items: [{ title: own('モデル', 'Model'), text: model, alone: true }, { title: own('コンテキスト', 'Context'), text: used }, { title: '5h', text: limits[0] }, { title: '7d', text: limits[1] }, { title: own('キャッシュ', 'Cache'), until: seconds + 252 }],
  more: [{ title: own('トークン数', 'Tokens'), text: '184,300 / 1,000,000' }, { title: own('キャッシュのヒット率', 'Cache hit rate'), text: '96%' }, { title: own('セッション ID', 'Session ID'), text: '3f2b8c1e-5a47-4d0c-9e6b-7a1d20c4f583' }, { title: own('バージョン', 'Version'), text: '2.1.358' }],
});
const infos = { 3: info('コスト・レイテンシ削減', 'Opus 5.6 / medium', '18%', '42%', '26%'), 5: info('調査', 'Sonnet 5.6 / high', '61%', '42%', '26%') };
const layouts = { tabs: async () => opened, active: async () => active, statuses: async () => statuses, running: async () => running, layout: async () => layout, panesBusy: async () => true, paneFolder: async () => 'web-app', paneStarted: async () => Math.floor(seconds) - 3900, paneCommands: async (_, panes) => panes.map((id) => commands[id] ?? null), paneFronts: async (_, panes) => panes.map((id) => ({ command: commands[id] ?? null, title: (scene === 'status' && { 3: 'ログイン後のリダイレクトを直して、試験を足す', 5: '調査' }[id]) || null, label: (scene === 'status' && { 3: '仕事', 5: '個人' }[id]) || null, info: (scene === 'status' || scene.startsWith('heading') ? infos[id] : null) ?? null, name: scene.startsWith('heading') ? ({ 3: own('コスト削減', 'Cost cuts'), 5: own('調査', 'Research') }[id] ?? null) : null, run: (scene.startsWith('heading') && { 3: { start: seconds * 1000 - 65_000, end: null, result: null, nth: 2 }, 5: { start: seconds * 1000 - 200_000, end: seconds * 1000 - 70_000, result: 'done', nth: 1 } }[id]) || null, status: ['status', 'symbols', 'icons', 'theme'].includes(scene) || scene.startsWith('heading') ? ({ 2: 'done', 3: 'working', 4: 'blocked', 5: 'error' }[id] ?? null) : null, message: null })) };
const backed = scene === 'background' || scene.endsWith('-idle');
const settings = { config: { worktree: { folder: '', naming: '', branch_naming: '' }, browser: { search: 'https://www.google.com/search?q=%s', home: '', links: 'tab', link_menu: true, link_preview: false, automation: true, zoom: 100, profile: '', profiles: { A1: '仕事' } }, general: { language: 'ja', confirm_close: true, check_updates: true, editor: '' }, appearance: { theme: scene !== 'theme' ? 'system' : matchMedia('(prefers-color-scheme: dark)').matches ? 'dark' : 'light', light_theme: scene === 'theme' ? 'colors.cream' : '', dark_theme: scene === 'theme' ? 'colors.blue-gray' : '', background_image: backed ? '/work/山.jpg' : '', background_strength: 40, transparency: 0, zoom: 100, animation: false, dim_unused: true, tab_names: scene !== 'icons', status_marks: scene === 'symbols' ? 'symbol' : 'dot' }, editor: { autosave: false, autosave_delay: 1000, wrap: true, whitespace: false, font: '', font_size: 0 }, files: { hidden: true, ignored: true }, notifications: { blocked: true, done: true, error: true, active: 'app', inactive: 'system', sound: false, content: true, badge: false }, changes: { tree: scene === 'changes-doing', split: scene === 'changes-split', wrap: true, spaces: true, base: '' }, terminal: { shell: '', font: '', font_size: 12, line_height: 1, padding: 8, cursor: 'block', cursor_blink: false, scrollback: 5000, shift_enter_newline: true, option_as_alt: false, yen_as_backslash: true, copy_on_select: false, paste_on_right_click: false, paste_on_middle_click: false, trim_indent_on_copy: false, program_can_copy: false }, themes: scene.startsWith('settings-theme') ? { 'custom-1': { title: '夜の海', base: 'dark', colors: { panel: '#10202c', accent: '#f59e0b' } }, 'custom-2': { title: 'カスタム 2', base: 'light', colors: {} } } : {}, projects: { '/work/web-app': { worktree: { setup: 'pnpm install', cleanup: 'docker compose down' } } } }, error: null, background: backed ? `data:image/svg+xml,${encodeURIComponent('<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 10"><rect width="16" height="10" fill="#f5a25d"/><path fill="#2b5876" d="M0 8l5-5 4 4 3-3 4 4v2H0z"/></svg>')}` : null, set: async () => {}, reload: async () => {} };
const phrase = (key, args) => ({ key, args });
const shortcut = (id, group, title, keys, more) => ({ id, group, title, keys, changed: false, problem: null, ...more });
settings.shortcuts = async () => [
  shortcut('settings', phrase('app-name'), phrase('menu-settings'), '⌘,'),
  shortcut('quit-all', phrase('app-name'), phrase('menu-quit-all'), null),
  shortcut('tab-new', phrase('menu-file'), phrase('menu-tab-new'), '⇧⌘T', { changed: true }),
  shortcut('pane-close', phrase('menu-file'), phrase('menu-pane-close'), '⌘W'),
  shortcut('find', phrase('menu-edit'), phrase('menu-find'), '⌘F', { changed: true, problem: phrase('error-shortcut-unreadable', { keys: 'cmd-f' }) }),
  shortcut('split-right', phrase('menu-pane'), phrase('menu-split-right'), '⌘D'),
  shortcut('pane-zoom', phrase('menu-pane'), phrase('menu-pane-zoom'), '⇧⌘↩'),
  shortcut('claude.start', 'Claude Code', 'Claude Code', '⌃⇧C', { changed: true }),
  shortcut('claude.resume', 'Claude Code', own('Claude Code（会話を再開）', 'Claude Code (Resume)'), null),
];
settings.setShortcut = () => Promise.reject(phrase('error-shortcut-taken', { keys: '⌘W', by: 'pane-close' }));
/** 新しいキーを聞かれた回数 */
let keyed = 0;
const model = { key: 'model', title: own('モデル', 'Model'), detail: own('opus・sonnet・haiku など。未設定の場合は、Claude Code の設定に従います。', 'Such as opus, sonnet, or haiku. Leave blank to follow the settings of Claude Code.'), choices: [], project: true, value: 'opus', own: null };
const claude = { themes_only: false, id: 'claude', programs: ['claude'], builtin: true, version: '1.0.0', author: '', name: 'Claude Code', detail: own('Claude Code を新しいタブで開きます。', 'Opens Claude Code in a new tab.'), enabled: true, problem: null, commands: [{ id: 'start', title: 'Claude Code', menu: 'tab-new', choices: null }, { id: 'resume', title: own('会話を再開', 'Resume a Conversation'), menu: 'tab-new', choices: null }], events: [], settings: [model, { ...model, key: 'mode', title: own('権限モード', 'Permission mode'), detail: '', choices: ['', 'plan'], value: '' }, { ...model, key: 'plan', title: own('計画から始める', 'Start with a plan'), detail: '', value: false }, { ...model, key: 'args', title: own('追加の引数', 'Additional arguments'), detail: own('例: --add-dir ../docs', 'e.g. --add-dir ../docs'), value: '--add-dir ../docs', code: true }], pages: [], setting_groups: [], setting_pages: [{ id: 'accounts', title: own('アカウント', 'Accounts'), heading: own('ログイン中のアカウント', 'Signed-in accounts'), icon: 'person', actions: [{ id: 'add', title: own('アカウントを追加', 'Add an account'), place: 'heading', icon: 'person-plus', input: null, waiting: null }, { id: 'use', title: own('切り替え', 'Switch'), place: 'row', icon: null, input: null, waiting: null }, { id: 'rename', title: own('名前を変更', 'Rename'), place: 'more', icon: null, input: own('名前', 'Name'), waiting: null }, { id: 'move', title: own('並べ替え', 'Reorder'), place: 'drag', icon: null, input: null, waiting: null }] }], themes: [] };
const used = (title, ratio, tone = null) => ({ title, ratio, text: own(`${ratio}% 使用済み`, `${ratio}% used`), tone });
/** アカウントのページの行。1 つ目には、5h の枠が無い。長いメールアドレスと、名前を付けたもの */
const signedIn = [
  { value: '', title: 'hanako@example.com', label: '', detail: own('株式会社サンプル · Max', 'Sample Inc. · Max'), current: true, actions: ['rename'], meters: [used('7d', 26), used('Fable', 16)] },
  { value: 'a', title: 'hanako.design-team.and-more@a-very-long-name.studio.example.com', label: own('仕事', 'Work'), detail: own('サンプル制作室 · Team', 'Sample Studio · Team'), current: false, actions: ['use', 'rename'], meters: [used('5h', 83, 'warning'), used('7d', 100, 'error'), used('Fable', 4)] },
  { value: 'b', title: own('個人', 'Personal'), label: '', detail: own('ログインしていません', 'Not signed in'), current: false, actions: ['use', 'rename'], meters: [] },
];
/** 設定のまとまり。group は組み合わせのとおり、group-custom はどれとも違う */
const part = (key, title, value, ...choices) => ({ ...claude.settings[0], key, title, detail: '', choices: ['', ...choices], value });
const grouped = {
  ...claude,
  settings: [part('model', own('モデル', 'Model'), 'opus', 'opus'), part('box', own('サンドボックス', 'Sandbox'), scene === 'settings-plugin-group-custom' ? 'full' : 'read-only', 'read-only', 'full'), part('ask', own('承認ポリシー', 'Approval policy'), 'on-request', 'on-request', 'never'), part('effort', 'effort', 'medium', 'medium')],
  setting_groups: [{ id: 'permissions', title: own('権限', 'Permissions'), detail: '', keys: ['box', 'ask'], sets: [{ title: own('指定なし', 'Not set'), detail: own('本体の設定に従う', 'Follows its own settings'), values: { box: '', ask: '' } }, { title: 'Read Only', detail: own('読むだけ。変更は確認', 'Reads only. Asks before changes'), values: { box: 'read-only', ask: 'on-request' } }, { title: 'Full Access', detail: own('制限も確認もなし', 'No limits and no questions'), values: { box: 'full', ask: 'never' } }] }],
};
const memo = { themes_only: false, id: 'memo', import: null, programs: [], version: '0.3.0', author: 'example', name: own('メモ', 'Memo'), detail: own('思いついたことを、1 つのファイルに書き足します。', 'Adds what comes to mind to a single file.'), enabled: false, problem: null, commands: [], events: [], settings: [], pages: [], setting_groups: [], setting_pages: [], themes: [] };
const broken = { themes_only: false, id: 'mine', programs: [], version: '', author: '', name: 'mine', detail: '', enabled: false, problem: 'TOML parse error at line 3, column 1', commands: [], events: [], settings: [], pages: [], setting_groups: [], setting_pages: [], themes: [] };
const dot = (color) => `data:image/svg+xml,${encodeURIComponent(`<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10"><circle cx="5" cy="5" r="4" fill="${color}"/></svg>`)}`;
const accounts = signedIn.map(({ value, title, label, meters }) => ({ value, title, label: label || null, meter: meters.filter((one) => one.title !== 'Fable').sort((a, b) => b.ratio - a.ratio)[0] ?? null, selected: value === 'a' }));
const agent = (plugin, name, color) => [{ command: 'start', title: name, picks: null }, { command: 'pick', title: own('アカウント選択', 'Choose an Account'), picks: accounts }, { command: 'resume', title: own('会話を再開', 'Resume a Conversation'), picks: null }].map((one) => ({ ...one, plugin, icon: dot(color) }));
const openers = [...agent('claude', 'Claude Code', 'orange'), ...agent('codex', 'Codex', 'cornflowerblue'), { plugin: 'memo', command: 'open', title: own('項目が 1 つのもの', 'With a single item'), icon: null, picks: null }];
const plugins = { all: [claude, memo, { ...claude, id: 'codex', name: 'Codex' }], pages: [], importers: [{ plugin: 'github', title: own('GitHub の Issue から取り込む', 'Import from a GitHub issue'), icon: dot('gray') }], load: async () => {}, choices: {}, starters: [{ plugin: 'claude', command: 'claude.start', title: 'Claude Code', icon: dot('orange'), options: [{ key: 'model', title: 'モデル', choices: ['', 'opus'], value: 'opus', own: null }, { key: 'effort', title: 'effort', choices: ['', 'high'], value: 'high', own: null }] }, { plugin: 'codex', command: 'codex.start', title: 'Codex', icon: dot('cornflowerblue'), options: [{ key: 'model', title: 'モデル', choices: ['', 'gpt-6.3-astra'], value: 'gpt-6.3-astra', own: null }, { key: 'effort', title: 'effort', choices: ['', 'low'], value: 'low', own: null }] }], isAgent: (command) => command === 'claude', agentName: (command) => (command === 'claude' ? 'Claude Code' : null), actionsOf: () => (scene === 'tab-menu' ? [{ title: own('会話を分岐', 'Fork Conversation'), icon: `data:image/svg+xml,${encodeURIComponent('<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10"><circle cx="5" cy="5" r="4" fill="orange"/></svg>')}` }] : []), iconOf: (command) => (command === 'claude' && (['status', 'icons'].includes(scene) || scene.startsWith('heading')) ? `data:image/svg+xml,${encodeURIComponent('<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10"><circle cx="5" cy="5" r="4" fill="orange"/></svg>')}` : null), openers: /^(plugin-menu|palette|split-menu)/.test(scene) ? openers : [], askPicks: async () => {}, rowsOf: () => signedIn, waitingFor: () => (scene === 'settings-plugin-accounts' ? own('ブラウザーでログインしてください…', 'Sign in with your browser…') : undefined), askRows: async () => {}, port: { namers: async () => ['claude'], choices: async () => Promise.reject(new Error('聞けない')), importables: async () => [['#7', own('ログインすると、いつもトップページに戻る', 'Signing in always goes to the top page')], ['#5', own('ダークモードで、入力欄の枠が見えない', 'The border of inputs is invisible in dark mode')], ['#3', own('一覧の並び順を覚えてほしい', 'Remember the order of the list')]].map(([label, title]) => ({ value: label, title, label })), linkImport: async () => {}, list: async () => (scene.startsWith('settings-plugin-group') ? [grouped] : [claude, memo, broken]) } };
const notices = [{ id: '1#a', status: null, title: own('セットアップが終わりました', 'Setup finished'), project: 'web-app', task: 'ログインを直す', detail: own('警告が 3 件あります。詳しくは、このタスクの 2 つ目のタブを見てください。', 'There are 3 warnings. See the second tab of this task for the details.') }, { id: '2.1', status: 'done', title: '', project: 'web-app', task: 'とても長い名前のタスクは、末尾が省略されるはずです', detail: 'claude' }, { id: '3.1', status: 'blocked', title: '', project: '日本語 フォルダ', task: 'second', detail: 'approve Bash: npm test' }];
/** メニューで選ばれた操作を受け取るもの */
const chosen = new Set();
const host = { onNoticeOpened: () => () => {}, onNotice: (act) => (['status', 'symbols', 'theme'].includes(scene) && notices.forEach(act), () => {}), version: async () => '0.0.0', nextKeys: async () => (scene === 'settings-shortcuts-change' && !keyed++ ? 'cmd+w' : new Promise(() => {})), stopKeys() {}, composing() {}, skillState: async () => null, installSkill: async () => {}, act() {}, onMenu: (act) => (chosen.add(act), () => chosen.delete(act)), onDrop: () => () => {}, onDrag: () => () => {}, onChange: () => () => {} };
// サイドパネルのファイルの一覧。前の版では使われない
const entry = (path, more) => ({ path, name: path, folder: false, link: false, ignored: false, ...more });
const folder = (path, more) => entry(path, { folder: true, ...more });
const lists = {
  '': { entries: [folder('.github'), folder('node_modules', { ignored: true }), folder('src'), folder('テスト用の データ', { link: true }), entry('.env', { ignored: true }), entry('.gitignore'), entry('Cargo.lock'), entry('Cargo.toml'), entry('Dockerfile'), entry('LICENSE'), entry('README.md'), entry('logo.png'), entry('main.ts'), entry('package.json'), entry('styles.css'), entry('とても長い名前のファイルは、末尾が切れて、乗せると全部が見える.md')], more: 0 },
  src: { entries: [folder('src/main/java', { name: 'main/java' }), entry('src/lib.rs', { name: 'lib.rs' }), entry('src/parser.rs', { name: 'parser.rs' }), entry('src/改行\nの名前', { name: '改行\nの名前' })], more: 12 },
};
const greeting = `import { format } from './format.ts';

/** あいさつを返す。空なら、名前を付けない */
export function greeting(name: string, times = 3): string {
  // 日本語と英語が混ざった行
  const words = Array.from({ length: times }, (_, i) => \`\${i + 1}: こんにちは、\${name || 'world'}\`);
  return words.filter((word) => /^\\d/.test(word)).join('\\n') ?? null;
}
`;
const texts = { read: async (_, path) => ({ text: path.endsWith('.ts') ? greeting : '# 題\n', format: { encoding: 'Shift_JIS', bom: false, crlf: true }, version: '1', size: 1, locked: null }), draft: async (_, path) => (path.endsWith('.ts') ? { path, text: greeting.replace('times = 3', 'times = 5'), format: { encoding: 'Shift_JIS', bom: false, crlf: true }, version: '0' } : null), draftPaths: async () => ['src/greeting.ts'], keepDraft: async () => {} };
const documents = new Documents(texts, () => settings.config.editor);
const files = new Files({ list: async (_, folders) => folders.map((one) => lists[one] ?? null), marks: async () => ({ src: 'changed', 'src/lib.rs': 'changed', 'src/parser.rs': 'conflicted', 'README.md': 'added' }), watch: () => () => {}, place: async () => '~/Projects/web-app.worktrees/fix-login', folder: async () => '/work/web-app', show: async () => {} }, () => settings.config.files);
const hit = (line, text, word) => ({ line, column: text.indexOf(word) + 1, text, marks: [[text.indexOf(word), text.indexOf(word) + word.length]] });
const searches = new Searches({
  names: async () => ({ found: [{ text: 'src/greeting.ts', ignored: false, marks: [[4, 9]] }, { text: 'src/components/GreetingPanel.svelte', ignored: false, marks: [[15, 20]] }, { text: 'docs/テスト用の greeting.md', ignored: false, marks: [[11, 16]] }, { text: 'dist/greeting.js', ignored: true, marks: [[5, 10]] }], more: false }),
  closeNames() {},
  contents: async (_, query, act) => (act([{ path: 'src/greeting.ts', hits: [hit(4, 'export function greeting(name: string, times = 3): string {', 'greeting'), hit(9, 'export const again = greeting;', 'greeting')] }, { path: 'src/components/GreetingPanel.svelte', hits: [hit(12, "import { greeting } from '../greeting.ts'; // とても長い行は、末尾が切れる", 'greeting')] }]), { names: ['src/greeting.ts', 'docs/greeting.md'], more: false }),
  stop() {},
});
const panel = Object.assign(new SidePanel({ setPanel: async () => {} }), {});
if (scene === 'files') panel.show('files');
if (scene === 'find') {
  panel.show('search');
  searches.of(1).change({ text: 'greeting', folder: 'src', exclude: '*.test.ts' });
}
if (scene.startsWith('changes')) panel.show('changes');
// ソース管理と差分
const doing = scene === 'changes-doing';
const rewritten = scene === 'changes-menu' || scene === 'changes-replace-moved';
const changed = (area, path, more) => ({ area, path, old: null, kind: 'changed', added: 4, deleted: 2, submodule: false, sides: null, ...more });
const listed = [
  ...(doing ? [changed('conflicted', 'src/parser.rs', { added: null, deleted: null, sides: { ours: 'changed', theirs: 'changed' } })] : []),
  changed('staged', 'src/main/java/Login.java', { added: 12, deleted: 0, kind: 'added' }),
  changed('staged', 'docs/日本語 の名前.md', { old: 'docs/old.md', kind: 'renamed', added: 1, deleted: 1 }),
  changed('unstaged', 'src/lib.rs', { added: 5, deleted: 3 }),
  changed('unstaged', 'src/a/very/long/path/that/does/not/fit/in/the/panel/index.ts', { added: 120, deleted: 1045 }),
  changed('unstaged', 'assets/logo.png', { added: null, deleted: null }),
  changed('unstaged', 'gone.txt', { kind: 'deleted', added: 0, deleted: 9 }),
  changed('untracked', 'src/new.rs', { kind: 'added', added: 3, deleted: 0 }),
];
const now = {
  top: '/work/web-app', prefix: '', branch: doing ? null : 'fix/login-redirect', head: '1234567890', upstream: doing ? null : { name: 'origin/fix/login-redirect', tip: '1', ahead: 2, behind: 1, rewritten, lease: rewritten ? '1' : null }, base: { name: 'origin/main', ahead: 4, behind: 2 },
  doing: doing ? { operation: 'rebase', branch: 'fix/login-redirect', step: [2, 5] } : null, files: listed, more: 0, staged: 'x', remote: true, next: doing ? null : 'commit',
};
const hunk = (old, now, title, ...lines) => ({ old, new: now, title, lines });
const patchOf = {
  'src/lib.rs': [hunk(12, 12, 'pub fn login(user: &User) -> Result<Session>', '     let session = Session::new(user);', '-    redirect("/home")', '+    redirect(session.next.unwrap_or("/home"))', ' }', ' '), hunk(40, 40, 'impl Session', '     /// 次に開く画面', '-    pub fn next(&self) -> &str {', '-        "/"', '+    pub fn next(&self) -> Option<&str> {', '+        // とても長い行は、折り返して、終わりまで見えるようにする。とても長い行は、折り返して、終わりまで見えるようにする。とても長い行は、折り返して、終わりまで見えるようにする', '+        self.next.as_deref()', '+    }', '     }', ' }', ' ')],
  'src/new.rs': [hunk(0, 1, '', '+fn main() {', '+\tprintln!("こんにちは");', '+}', '\\ No newline at end of file')],
  'docs/日本語 の名前.md': [hunk(1, 1, '', '-# 前の題', '+# 新しい題', ' ', ' 本文', ' ')],
  'src/main/java/Login.java': [hunk(0, 1, '', ...Array.from({ length: 12 }, (_, i) => `+  line ${i + 1};`))],
};
const difference = {
  read: async () => now,
  files: async () => ({ from: 'index', to: 'work', files: listed.filter(({ area }) => area !== 'staged'), more: 0 }),
  patches: async (_, __, ___, all) => all.map(({ path }) => ({ hunks: patchOf[path] ?? [], binary: path.endsWith('.png'), cut: false, modes: null, version: path })),
  text: async () => null,
  commits: async () => [{ id: 'abcdef1234', parents: [], author: 'example', time: 0, subject: 'ログインの後の移り先を直す' }],
  branches: async () => [['fix/login-redirect', false, true], ['main', false, false], ['feat/とても長い名前のブランチは、末尾が切れて、乗せると全部が見える', false, false, '/work/web-app.worktrees/x'], ['origin/release', true, false]].map(([name, remote, current, elsewhere = null]) => ({ name, remote, current, elsewhere, time: 0, subject: '最後のコミットの題' })),
  discarded: async () => [{ id: '1', time: 0, paths: ['src/lib.rs', 'a'] }],
};
const changes = new ChangeStore(difference, files);
const diffs = new DiffStore(difference, () => true);
// 差分に付けたメモ。3 つ目は、付けた行が書き換えられたもの
const note = (id, line, text, more) => ({ id, path: 'src/lib.rs', old: false, from: line, to: line, quote: '', text, sent: null, ...more });
const notes = [note(1, 13, '外から来る値なので、同じサイトの中だけに限ってください。'), note(2, 41, 'ここは残してください。', { old: true, to: 42, sent: 1 }), note(3, 60, '名前を next_path にしてください。', { quote: 'fn next()', sent: 1 })];
const reviews = new ReviewStore({ read: async () => ({ base: null, branch: 'fix/login-redirect', draft: '', viewed: ['assets/logo.png'], notes: scene === 'changes-notes' ? notes : [] }), act: async () => {}, places: async () => ({ 1: [13, 13], 2: [41, 42] }) }, () => {});
// 新しい版。ダウンロードの途中で止まったままにする
const newer = ['update', 'updating', 'settings-update'].includes(scene) ? '1.2.3' : null;
const updates = { possible: true, checking: false, found: newer, result: null, asking: scene === 'updating', dismissed: scene !== 'update', start: async () => {}, check: async () => {}, port: { install: (progress) => (progress(42), new Promise(() => {})), cancel() {} } };
const problem = scene === 'browser-problem' ? { key: 'browser-problem-refused', args: {} } : null;
const visits = [
  { url: 'http://localhost:3000/', title: 'はじめ', count: 40, last: 1766600000 },
  { url: 'https://developer.example/docs/css', title: 'CSS の一覧', count: 12, last: 1766500000 },
  { url: 'https://issues.example/web-app/12', title: '', count: 3, last: 1766400000 },
];
const pagePort = { focus() {}, history: async () => visits, servers: async () => [{ port: 3000, command: 'node' }, { port: 8000, command: 'python3' }], sites: async () => [{ site: 'https://meet.example', allows: { camera: true, microphone: false } }], tool: async () => null };
const savings = scene === 'browser-size' ? [{ id: 1, file: '/work/report.csv', percent: 40, now: 'going' }] : [];
const pages = { holes: [], savings, acted: null, hovered: null, focused: null, covered: false, over: () => {}, open: () => () => {}, opened: () => [], start: () => () => {}, port: pagePort, of: (tab, data) => ({ tab, url: '', title: '', loading: scene === 'browser', progress: 40, back: true, forward: false, problem, asking: null, sound: false, muted: false, zoom: 100, apart: false, ...data }) };
const readings = { all: new Map(), learn: async () => {} };
mount(App, { target: document.getElementById('app'), props: { app: { format: t, workspace, settings, plugins, pages, files, documents, searches, changes, diffs, reviews, panel, updates, readings, layouts, terminals, host } } });
const called = { running: 'terminals', palette: 'palette', quick: 'file-open' }[scene.split('-')[0]];
if (called) {
  await wait(100);
  [...chosen].forEach((act) => act(called));
}

if (scene === 'browser-menu') {
  await wait(200);
  document.querySelector(`[aria-label="${t('page-menu')}"]`).click();
}
// フォルダを開いて、中の 1 つを選ぶ
if (scene === 'files') {
  await wait(200);
  const row = (name) => [...document.querySelectorAll('[role="treeitem"]')].find((one) => one.textContent.includes(name));
  row('src')?.click();
  await wait(100);
  row('lib.rs')?.click();
}
// コミットの欄に書き、メニューかダイアログを開く
if (scene.startsWith('changes')) {
  await wait(300);
  const box = document.querySelector('aside textarea');
  if (box) box.value = 'ログインの後の移り先を直す';
  box?.dispatchEvent(new Event('input', { bubbles: true }));
  if (scene === 'changes-branch') document.querySelector('aside .branch')?.click();
  if (scene === 'changes-replace-moved') {
    [...document.querySelectorAll('aside button')].find((one) => one.textContent.trim() === t('change-replace'))?.click();
    await wait(100);
    difference.read = async () => ({ ...now, upstream: { ...now.upstream, tip: '2', lease: '2' } });
    await changes.of(1).load();
  }
  if (scene === 'changes-discard') document.querySelector(`aside [aria-label="${t('change-discard-all')}"]`)?.click();
  // 行の番号を押して、メモを書く欄を出す
  if (scene === 'changes-notes') {
    document.querySelector('[data-path="src/new.rs"] .number')?.dispatchEvent(new PointerEvent('pointerdown', { bubbles: true }));
    window.dispatchEvent(new PointerEvent('pointerup'));
  }
  if (scene === 'changes-menu') {
    const button = document.querySelector(`aside [aria-label="${t('change-menu')}"]`);
    button?.dispatchEvent(new PointerEvent('pointerdown', { bubbles: true }));
    await wait(100);
    button?.click();
  }
}
// 見出しの情報に乗せるか、名前を押す
if (scene.startsWith('heading-')) {
  await wait(1300);
  if (scene === 'heading-name') document.querySelector('.head button.name')?.click();
  else document.querySelector('.head .items > span')?.dispatchEvent(new PointerEvent('pointerover', { bubbles: true, clientX: 1, clientY: 1 }));
}
if (scene === 'updating') {
  await wait(100);
  document.querySelector('dialog form')?.requestSubmit();
}

// 設定の画面。前の版では押せないので、何も起きない
if (scene.startsWith('settings')) {
  await wait(100);
  document.querySelector(`[aria-label="${t('settings-open')}"]`).click();
  await wait(50);
  // 分類の名前で開く。settings-project- で始まるものは、先にプロジェクトを選ぶ
  const page = { update: 'general', theme: 'appearance', 'theme-end': 'appearance', 'theme-remove': 'appearance', 'terminal-end': 'terminal', 'shortcuts-change': 'shortcuts', plugin: 'plugins', 'plugin-accounts': 'plugins', 'plugin-commands': 'plugins', 'plugin-group': 'plugins', 'plugin-group-custom': 'plugins', settings: 'general' }[scene.replace(/^settings-(project-)?/, '')] ?? scene.replace(/^settings-(project-)?/, '');
  if (scene.startsWith('settings-project')) {
    document.querySelector('dialog header [aria-haspopup="listbox"]')?.click();
    await wait(50);
    // 1 つ目は画像を選んだもの、2 つ目（named）は表示名を決めたもの
    [...document.querySelectorAll('dialog header [role="option"]')].at(scene === 'settings-project-named' ? 2 : 1)?.click();
    await wait(50);
  }
  [...document.querySelectorAll('dialog nav button')].find((button) => button.textContent.trim().startsWith(t(`settings-page-${page}`)))?.click();
  await wait(50);
  // 項目を探したところと、見つけたものを選んだところ。前の版に無ければ、何もしない
  if (['settings-search', 'settings-found'].includes(scene)) {
    const input = document.querySelector('dialog nav input');
    if (input) input.value = own('文字', 'text');
    input?.dispatchEvent(new Event('input', { bubbles: true }));
    await wait(50);
    if (scene === 'settings-found') document.querySelector('dialog nav button')?.click();
  }
  // 一覧から詳細を開く。前の版に無ければ、何もしない
  if (scene.startsWith('settings-plugin') && scene !== 'settings-plugins') [...document.querySelectorAll('.item > button')].find((button) => button.textContent.includes('Claude'))?.click();
  // そこから子ページへ。ダブルクリックの続きとみなされないように、少し待つ
  if (['settings-plugin-accounts', 'settings-plugin-commands'].includes(scene)) {
    await wait(300);
    [...document.querySelectorAll('.item > button')].at(scene === 'settings-plugin-commands' ? -1 : 0)?.click();
  }
  if (scene === 'settings-plugin-group') {
    await wait(300);
    [...document.querySelectorAll('dialog .control [aria-haspopup="listbox"]')].at(1)?.click();
  }
  // 作ったテーマの編集と、削除の確認
  if (scene.startsWith('settings-theme')) {
    document.querySelector(`[aria-label="${t('settings-theme-edit-name', { theme: '夜の海' })}"]`)?.click();
    await wait(300);
    if (scene !== 'settings-theme') document.querySelector('dialog .scroll')?.scrollTo(0, 9999);
    if (scene === 'settings-theme-remove') [...document.querySelectorAll('dialog button')].find((button) => button.textContent.trim() === t('settings-theme-remove-submit'))?.click();
  }
  // 行を押して、ほかの操作のキーを打った後
  if (scene === 'settings-shortcuts-change') [...document.querySelectorAll('dialog button')].find((button) => button.textContent.trim() === t('menu-quit-all'))?.click();
  if (['settings-terminal-end', 'settings-update'].includes(scene)) document.querySelector('dialog .scroll')?.scrollTo(0, 9999);
}

// 動いている途中のタブを閉じる確認
if (scene === 'close-tab') {
  await wait(100);
  document.querySelector('.close')?.click();
}

// 保存に失敗したダイアログ
if (scene === 'dialog') {
  await wait(100);
  document.querySelector(`nav button[aria-label="${t('task-new')}"]`).click();
  await wait(100);
  const input = document.querySelector('dialog input');
  input.value = 'x';
  input.dispatchEvent(new Event('input', { bubbles: true }));
  await wait(50);
  document.querySelector('dialog form').requestSubmit();
}

// 一番下のタスクのメニュー、そこから開いた削除の確認
if (['menu', 'remove', 'remove-stopped', 'remove-refused'].includes(scene)) {
  await wait(100);
  const row = [...document.querySelectorAll('nav li')].at(-1);
  const { left, top } = row.getBoundingClientRect();
  row.querySelector('.task').dispatchEvent(new MouseEvent('contextmenu', { bubbles: true, clientX: left + 100, clientY: top + 20 }));
  await wait(50);
  if (scene !== 'menu') [...document.querySelectorAll('[role="menu"] button')].find((button) => button.textContent.trim() === t('task-remove'))?.click();
  await wait(50);
  // 消す前のコマンドが失敗して、止まったところ
  if (['remove-stopped', 'remove-refused'].includes(scene)) document.querySelector('dialog form').requestSubmit();
}

// プロジェクトのメニューと、スヌーズ中のもの
if (['project-menu', 'project-snoozed'].includes(scene)) {
  if (scene === 'project-snoozed') workspace.view.change({ snoozed: { 2: Math.floor(Date.now() / 1000) + 3600 }, folds: { snoozed: false } });
  await wait(100);
  const head = document.querySelector('nav section .head');
  const { left, top } = head.getBoundingClientRect();
  head.dispatchEvent(new MouseEvent('contextmenu', { bubbles: true, clientX: left + 60, clientY: top + 16 }));
  await wait(50);
  document.querySelector('nav [role="menu"]:popover-open button[popovertarget]')?.click();
}

// 分割のメニューと、下に開くもの
if (scene === 'split-menu') {
  await wait(100);
  document.querySelector(`.head [aria-label="${t('tab-split')}"]`).click();
  await wait(50);
  [...document.querySelectorAll('.head [role="menu"]:popover-open > button[popovertarget]')].at(-2)?.click();
}

// 本物のページは画面の下に敷くので、代わりのものを、穴の所に置く
if (scene === 'browser-idle') {
  await wait(100);
  const { left, top, width, height } = document.querySelector('.hole').getBoundingClientRect();
  const under = document.createElement('div');
  under.style = `position:fixed;z-index:-1;left:${left}px;top:${top}px;width:${width}px;height:${height}px;background:white;color:black;font:20px sans-serif`;
  under.textContent = 'ログイン';
  document.body.append(under);
}

// タブのメニューと、横に開く一覧。前の版に無ければ、メニューだけ
if (scene === 'tab-menu') {
  await wait(100);
  const { left, top } = document.querySelector('.tab').getBoundingClientRect();
  document.querySelector('.tab').dispatchEvent(new MouseEvent('contextmenu', { bubbles: true, clientX: left + 40, clientY: top + 12 }));
  await wait(50);
  document.querySelector('[role="menu"]:popover-open button[popovertarget]')?.click();
}

// 「+」の隣の、プラグインのメニューと、「›」で横に開く項目、その中の選択肢。前の版に無ければ、メニューだけ
if (scene.startsWith('plugin-menu')) {
  await wait(100);
  document.querySelector(`[aria-label="${t('tab-new-other')}"]`)?.click();
  await wait(50);
  if (scene !== 'plugin-menu') document.querySelector('[role="menu"]:popover-open .more')?.click();
  await wait(50);
  if (scene === 'plugin-menu-picks') document.querySelector('.beside:popover-open button[popovertarget]')?.click();
}

// 1 つのペインだけを広げる
if (scene === 'zoom') {
  await wait(100);
  document.querySelector(`[aria-label="${t('pane-zoom')}"]`)?.click();
}

// ターミナルの検索の欄で、正規表現を選んだところ。前の版に無ければ、検索の欄だけ
if (scene === 'terminal-find') {
  await wait(300);
  [...chosen].forEach((act) => act('find'));
  await wait(100);
  document.querySelector(`[role="search"] [aria-label="${t('find-regex')}"]`)?.click();
  const input = document.querySelector('[role="search"] input');
  if (input) input.value = 'w[a-z]+';
  input?.dispatchEvent(new Event('input', { bubbles: true }));
}

// ターミナルの中の右クリック。前の版に無ければ、何もしない
if (scene === 'terminal-menu') {
  await wait(300);
  document.querySelector('.xterm')?.dispatchEvent(new MouseEvent('contextmenu', { bubbles: true, clientX: 420, clientY: 120 }));
}

// 入りきらないタブの一覧。前の版に無ければ、何もしない
if (scene === 'tab-list') {
  await wait(200);
  document.querySelector('.title-row > button[popovertarget]')?.click();
}

// 1 つ目のプロジェクトを折りたたむ。前の版に無ければ、何もしない
if (scene === 'fold') document.querySelector('nav section .fold [aria-expanded="true"], nav section [aria-expanded="true"]')?.click();
if (scene === 'search') {
  const input = document.querySelector('nav input');
  if (input) input.value = 'second';
  input?.dispatchEvent(new Event('input', { bubbles: true }));
}

// タスクをアーカイブしたすぐ後。前の版に無ければ、何もしない
if (scene === 'arranged') {
  await wait(100);
  document.querySelector('[data-task="1"] .tool button')?.click();
}

// 乗せたときの説明
if (scene === 'tooltip') {
  await wait(100);
  document.querySelector(`nav button[aria-label="${t('project-add-hint')}"]`)?.dispatchEvent(new PointerEvent('pointerover', { bubbles: true }));
}

// 新しいタスクで、エージェントを決めて開く。branch は、ベースの候補も。used は、もう使っているブランチの続き
if (scene.startsWith('new-task')) {
  workspace.view.change({ starter: 'claude.start' });
  await wait(100);
  document.querySelector(`nav button[aria-label="${t('task-new')}"]`).click();
  await wait(100);
  const base = document.querySelector('dialog [role="combobox"]');
  if (scene === 'new-task-branch') base?.click();
  // ワークツリーを作らない
  if (scene === 'new-task-off') [...document.querySelectorAll('dialog [type="radio"]')].at(-1)?.click();
  if (scene.startsWith('new-task-import')) document.querySelector('dialog .title button')?.click();
  if (scene === 'new-task-imported') {
    await wait(100);
    [...document.querySelectorAll('dialog[open]')].at(-1)?.querySelector('[role="option"]')?.click();
  }
  if (scene === 'new-task-used' && base) {
    base.focus();
    base.value = 'fix/login';
    base.dispatchEvent(new Event('input', { bubbles: true }));
    base.blur();
    await wait(50);
    const use = [...document.querySelectorAll('dialog [aria-haspopup="listbox"]')].find((button) => button.previousElementSibling?.textContent === t('task-branch-use'));
    use?.click();
    use?.popoverTargetElement?.querySelector('button:last-of-type')?.click();
  }
}

// 探す画面に打ったところと、選んだものの続きを選ぶところ。前の版に無ければ、何もしない
if (['palette-typed', 'palette-none', 'palette-inside'].includes(scene)) {
  await wait(300);
  const input = document.querySelector('dialog input');
  if (input) input.value = { 'palette-typed': own('タ', 'ta'), 'palette-none': '>zzz', 'palette-inside': own('アカウント', 'choose') }[scene];
  input?.dispatchEvent(new Event('input', { bubbles: true }));
  await wait(50);
  if (scene === 'palette-inside') input?.form.requestSubmit();
}

// 新しいタスクのダイアログで、作る先の一覧を開く
if (scene === 'select') {
  await wait(100);
  document.querySelector(`nav button[aria-label="${t('task-new')}"]`).click();
  await wait(50);
  document.querySelector('dialog [aria-haspopup="listbox"]')?.click();
}
