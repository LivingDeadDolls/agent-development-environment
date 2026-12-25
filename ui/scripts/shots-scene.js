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
import { Projects } from '/src/app/projects.svelte.ts';
import { Quicks } from '/src/app/quicks.svelte.ts';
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
    { id: 1, name: 'web-app', path: '/work/web-app', folder_name: 'web-app', icon: '/work/web-app/docs/logo.svg', group: '' },
    { id: 2, name: '日本語 フォルダ', path: '/work/japanese', folder_name: 'japanese', icon: null, group: '' },
  ],
  tasks: [
    { id: 1, project: 1, title: 'ログインを直す', folder: null },
    { id: 2, project: 1, title: 'とても長い名前のタスクは、末尾が省略されるはずです', folder: null },
    { id: 3, project: 2, title: 'second', folder: '/work/japanese.worktrees/second' },
  ].map((task) => ({ making: null, pinned: false, archived: null, snoozed: null, unread: false, muted: false, state: '', note: '', active: 0, parent: null, by_cli: false, auto: false, ...task })),
};
// 用意の途中のタスクと、止まったタスク
if (scene.startsWith('making')) {
  const plan = { place: { kind: 'new', branch: '', base: '' }, launch: { command: 'claude.start', prompt: '' } };
  const making = scene === 'making' ? { plan, step: 'create', error: null } : { plan, step: null, error: { key: 'error-worktree-failed' } };
  board.tasks[0] = { ...board.tasks[0], making };
}
// ピン留めしたものと、片付けたもの
if (['arranged', 'archived', 'chosen'].includes(scene)) {
  const [first, , pinned] = board.tasks;
  Object.assign(pinned, { pinned: true, state: 'in-review' });
  Object.assign(first, { state: 'in-progress', note: 'リダイレクト先を記録し、ログインの後で戻す\n残り: 試験', muted: true });
  const more = [{ title: '検索を速くする', archived: 100 }, { title: '依存を上げる', archived: 99 }, { title: 'CSV を出す', snoozed: new Date(2030, 0, 7, 9).getTime() / 1000 }, { title: '返事を待っている件', snoozed: 0 }, { title: '読み込みの失敗を調べる', unread: true, note: '再現の手順は docs/bug.md' }];
  board.tasks.push(...more.map((task, i) => ({ ...board.tasks[1], id: i + 4, project: 1 + (i % 2), ...task })));
}
// 中のエージェント・分けたタスク・グループ・まとめ方
const inside = ['agents', 'details', 'grouped', 'by-state', 'view-menu', 'compact'].includes(scene);
const moment = Math.floor(Date.now() / 1000);
if (inside) {
  board.projects.push({ id: 3, name: 'cli', path: '/work/cli', folder_name: 'cli', icon: null });
  board.projects.forEach((project, i) => (project.group = i === 1 ? '' : own('仕事', 'Work')));
  const note = own('リダイレクト先を記録し、**ログインの後**で戻す。\n\n- [x] 戻り先を覚える\n- [ ] 試験を足す', 'Remember the page, and go back **after login**.\n\n- [x] Keep the page\n- [ ] Add tests');
  Object.assign(board.tasks[0], { state: 'in-progress', note, active: moment - 200 });
  Object.assign(board.tasks[1], { parent: 1, active: moment - 7200 });
  Object.assign(board.tasks[2], { active: moment - 90000 });
  const more = [{ parent: 1, title: own('試験を足す', 'Add tests'), state: 'done' }, { parent: 4, title: own('古い試験を消す', 'Remove old tests') }, { project: 3, title: own('引数の説明を直す', 'Fix the usage text'), state: 'in-review', unread: true }];
  board.tasks.push(...more.map((task, i) => ({ ...board.tasks[1], id: i + 4, project: 1, state: '', active: moment - 600, parent: null, folder: null, ...task })));
}
const drawing = (svg) => `data:image/svg+xml,${encodeURIComponent(svg)}`;
const workspace = new Workspace({
  worktrees: async () => {
    const days = (count) => Math.floor(Date.now() / 1000) - count * 86400;
    const tree = (folder, more) => ({ project: 1, folder: `/work/web-app.worktrees/${folder}`, branch: folder, task: null, made: true, merged: false, used: days(3), busy: false, problem: null, saveable: false, idle: false, ...more });
    return [
      tree('fix-login', { task: 1, merged: true, used: days(12) }),
      tree('chore-deps', { merged: true, used: days(40), idle: true }),
      tree('feat-とても長い名前のブランチは、折り返すはずです-とても長い名前のブランチは、折り返すはずです', {}),
      tree('spike', { problem: { key: 'error-worktree-changed', args: { folder: '' } }, saveable: true }),
      tree('locked', { problem: { key: 'error-worktree-pinned', args: { folder: '/work/web-app.worktrees/locked' } } }),
      tree('second', { project: 2, task: 3, busy: true, used: days(0) }),
    ];
  },
  madeWorktree: async () => true,
  folderSize: async (folder) => (folder.endsWith('locked') ? null : folder.length * 4.1e7),
  // 1 つ目は、周りに透明の余白があるもの。2 つ目は無く、settings-project-named のときだけ縦長のもの
  projectImage: async (id) => {
    if (id === 1) return drawing('<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10"><rect x="1" y="1" width="8" height="8" rx="2" fill="teal"/><path fill="orange" d="M5 3h2v4H5z"/></svg>');
    return scene === 'settings-project-named' ? drawing('<svg xmlns="http://www.w3.org/2000/svg" width="10" height="20" viewBox="0 0 10 20"><path fill="teal" d="M0 0h10v10H0z"/><path fill="orange" d="M0 10h10v10H0z"/></svg>') : null;
  },
  openTask: async () => {},
  saveView: async () => {},
  changeTasks: async (ids, change) => ({ ...board, tasks: board.tasks.map((task) => (ids.includes(task.id) ? { ...task, ...change } : task)) }),
  canHaveWorktrees: async () => true,
  branches: async () => [{ name: 'fix/login', remote: false, folder: '/work/web-app.worktrees/fix-login', task: 1 }, { name: 'main', remote: false, folder: '/work/web-app', task: null }, { name: 'origin/main', remote: true, folder: null, task: null }, { name: 'origin/feature/a-long-name-of-a-branch', remote: true, folder: null, task: null }],
  taskBranches: async () => [[1, 'fix/login-redirect'], [4, 'test/login']],
  ports: async () => [{ task: 1, pane: 3, pid: 100, port: 3000, program: 'node' }, { task: 1, pane: 3, pid: 101, port: 24678, program: 'node' }],
  addTask: () => Promise.reject({ key: 'error-task-title-blank' }),
});
if (scene === 'empty') workspace.error = { key: 'error-store-failed' };
else if (scene === 'welcome') workspace.board = { projects: [], tasks: [] };
else workspace.board = board;
// 前の版には view が無い
workspace.view?.change({ hidden: scene === 'hidden', folds: { archived: scene !== 'archived', snoozed: scene !== 'archived' } });
if (scene === 'grouped') workspace.view?.change({ items: ['state', 'note', 'agents', 'plugins', 'branch', 'ports', 'time'], folds: { 2: true } });
if (scene === 'by-state') workspace.view?.change({ group: 'state', sort: 'attention', filters: ['attention'], hiddenProjects: [2] });
if (scene === 'compact') workspace.view?.change({ group: 'none', compact: true });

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
const history = () => ({ id: 109, root: { pane: { id: 9, kind: 'history', number: 1, data: null } }, focused: 9 });
const single = (id) => ({ id: id + 100, root: pane(id), focused: id });
// 無効にしたプラグインのページ
const page = { split: { id: 95, direction: 'right', ratio: 0.5, children: [pane(1), { pane: { id: 2, kind: 'memo.main', number: 1 } }] } };
/** ターミナルと、ブラウザーのページ。ページは画面の下に敷くものなので、穴の所は、ここでは白くなる */
const web = (data) => ({ split: { id: 95, direction: 'right', ratio: 0.4, children: [pane(1), { pane: { id: 2, kind: 'browser', number: 1, data } }] } });
const split = { id: 100, root: { split: { id: 99, direction: 'right', ratio: 0.6, children: [pane(1), { split: { id: 98, direction: 'down', ratio: 0.5, children: [pane(3), pane(4)] } }] } }, focused: 1 };
const pair = { id: 97, root: { split: { id: 96, direction: 'right', ratio: 0.5, children: [pane(5), pane(6)] } }, focused: 5 };
// 会話。やり取りと状態は、場面ごとに決める
const tool = (kind, title, progress = 'completed') => ({ type: 'tool', title, kind, progress, places: [] });
const step = (text, progress = 'completed') => ({ text, progress });
const asked = [
  { type: 'user', text: 'ログインした後、元のページに戻るように直して', attachments: [] },
  { type: 'thought', text: '**戻り先の決まり方を調べる**\n\nまず、ログインの処理を読む。' },
  tool('read', 'src/login.ts'),
  tool('search', '`redirect` を検索'),
  { type: 'agent', text: '原因が分かりました。`redirect()` に、いつも `/` を渡しています。' },
];
/** 1 色の画像の URL（base64 の PNG） */
const picture = (color, width, height) => {
  const canvas = Object.assign(document.createElement('canvas'), { width, height });
  const context = canvas.getContext('2d');
  context.fillStyle = color;
  context.fillRect(0, 0, width, height);
  return canvas.toDataURL('image/png');
};
const helper = (number) => ({ type: 'subagent', title: number === 6 ? '画面の試験' : '似た不具合を探す', detail: number === 6 ? 'ログインの試験を書いて動かす' : 'ほかの画面で、戻り先が決め打ちになっている所を洗い出す', model: number === 6 ? 'Sonnet' : 'Haiku', progress: 'in_progress', stoppable: true, since: Math.floor(Date.now() / 1000) - (number === 6 ? 64 : 21) });
const talks = {
  chat: {
    items: [
      ...asked,
      tool('edit', 'src/login.ts'),
      tool('execute', 'npm test -- login'),
      { type: 'plan', steps: [step('戻り先を覚える'), step('試験を足す')] },
      { type: 'agent', text: '直しました。ログインの前に開いていたページへ戻ります。\n\n### 変更点\n\n- [src/login.ts](src/login.ts:3) で、戻り先を `next` から読む\n- **外のサイト**には戻さない\n\n```ts\nconst next = safe(query.next) ?? "/";\n```\n\n| 開いていたページ | 戻り先 |\n| --- | --- |\n| `/cart` | `/cart` |\n| なし | `/` |' },
      { type: 'end', result: 'done', seconds: 83, detail: '', work: { from: '1', to: { tree: '2', head: null, time: 0 }, files: 3, added: 24, deleted: 6 } },
    ],
  },
  'chat-ask': {
    items: [...asked, { type: 'plan', steps: [step('戻り先を覚える'), step('試験を動かす', 'in_progress'), step('変更点をまとめる', 'pending')] }, tool('execute', 'npm test -- login', 'pending'), { type: 'permission', tool: 7, options: [{ id: 'a', name: 'Yes', kind: 'allow_once' }, { id: 'b', name: "Yes, and don't ask again for: npm test", kind: 'allow_always' }, { id: 'c', name: 'No', kind: 'reject_once' }], answer: null }],
    view: { phase: 'working', asks: [8], queue: [{ id: 1, text: '終わったら、変更点を README にも書いて', attachments: [] }] },
  },
  'chat-question': {
    items: [...asked, { type: 'question', message: '戻り先が無いときは、どこを開きますか？', fields: [{ key: 'to', title: '', detail: '', required: true, kind: 'one', picks: [{ value: '1', name: 'トップページ', detail: '今と同じ動きです' }, { value: '2', name: 'マイページ', detail: 'ログインした人の名前が出るページです' }], default: '1' }, { key: 'other', title: 'ほかの答え', detail: '', required: false, kind: 'text', picks: [], default: null }], answer: null }],
    view: { phase: 'working', asks: [6] },
  },
  'chat-work': { items: [...asked, { type: 'plan', steps: [step('戻り先を覚える'), step('試験を動かす', 'in_progress'), step('変更点をまとめる', 'pending')] }, tool('execute', 'npm test -- login', 'in_progress')], view: { phase: 'working', since: Math.floor(Date.now() / 1000) - 72, next: 'codex' } },
  'chat-queue': {
    items: [...asked, { type: 'compaction', progress: 'completed', summary: '戻り先の決まり方を調べ、`src/login.ts` を直した。', error: '', before: 142000, after: 18000 }, tool('execute', 'npm test -- login', 'cancelled'), { type: 'end', result: 'stopped', seconds: 72, detail: '', spot: {} }],
    view: { queue: [{ id: 1, text: '終わったら、変更点を README にも書いて', attachments: [] }, { id: 2, text: 'とても長い指示は、1 行に収まる所までを見せて、残りは編集を押したときに全部を見せるので、ここでは終わりが切れて見える', attachments: [] }, { id: 3, text: '最後に、差分を見直して', attachments: [] }], held: 1, origin: 7 },
  },
  'chat-stopped': { items: [...asked, tool('execute', 'npm test -- login', 'failed'), { type: 'end', result: 'failed', seconds: 72, detail: '使える回数の上限に達しました', spot: {} }] },
  'chat-rich': {
    items: [
      { type: 'user', text: '直した画面を見せて', attachments: [] },
      tool('other', '画面を撮る'),
      { type: 'agent', text: `直した画面です。\n\n![直した画面](${picture('#2b5876', 480, 200)}) ![外の画像](https://example.com/shot.png)\n\n詳しくは [https://github.com/example/app](https://example.net/app) に書きました。\n\n\`\`\`ts\n// 戻り先を、同じサイトの中だけに限る\nexport const safe = (next?: string): string => (next?.startsWith('/') ? next : '/');\n\`\`\`` },
      { type: 'image', mime: 'image/png' },
      { type: 'end', result: 'done', seconds: 12, detail: '', spot: {} },
    ],
    view: { usage: { used: 158_000, size: 200_000, cost: { amount: 1.84, currency: 'USD' } } },
  },
  'chat-find': { items: Array.from({ length: 6 }, () => asked).flat() },
  'chat-rewound': { items: [...asked, { type: 'end', result: 'done', seconds: 83, detail: '', spot: {} }, { type: 'rewound', turns: 2 }], view: { undo: true } },
  'chat-rewind': { items: [...asked, { type: 'end', result: 'done', seconds: 83, detail: '', spot: {} }] },
  'chat-subagents': {
    items: [...asked, helper(6), tool('execute', 'npm test -- login', 'in_progress'), helper(8)],
    view: {
      phase: 'working',
      since: Math.floor(Date.now() / 1000) - 72,
      asks: [10],
      asked: [
        { number: 9, within: 6, item: tool('execute', 'npm install --save-dev playwright', 'pending') },
        { number: 10, within: 6, item: { type: 'permission', tool: 9, options: [{ id: 'a', name: 'Yes', kind: 'allow_once' }, { id: 'c', name: 'No', kind: 'reject_once' }], answer: null } },
      ],
      subagents: [6, 8].map((number) => ({ number, item: helper(number) })),
    },
  },
  'chat-subagent': { items: [...asked, helper(6)], view: { phase: 'working', since: Math.floor(Date.now() / 1000) - 72, subagents: [{ number: 6, item: helper(6) }] } },
  'chat-new': { items: [], view: { title: '' } },
  'chat-many': { items: [], view: { title: '' }, draft: 'ログインした後、元のページに戻るように直して' },
  'chat-quota': { items: [...asked, tool('execute', 'npm test -- login', 'in_progress'), { type: 'end', result: 'quota', seconds: 72, detail: '' }], view: { quota: { resets: Math.floor(Date.now() / 1000) + 5400, tries: 0, auto: false, retry: null } } },
  'chat-switched': { items: [...asked, { type: 'end', result: 'limit', seconds: 72, detail: '' }, { type: 'note', note: 'switched', name: 'codex', value: 'claude' }], view: { agent: 'codex', briefing: true, origin: 7, born: 'handed' } },
  'chat-attach': {
    items: [{ type: 'user', text: 'この画面のとおりに直して', attachments: [{ id: 1, name: '画面の写し.png', type: 'image', width: 1600, height: 1000, bytes: 1, path: null }, { id: 2, name: '仕様.pdf', type: 'file', path: '/work/仕様.pdf', folder: false }, { id: 6, name: 'login.ts:3-10', type: 'excerpt', source: 'diff', uri: 'file:///work/web-app/src/login.ts#L3-10', brief: 'redirect("/");', lines: 8, bytes: 200, note: '' }] }, ...asked.slice(1)],
    view: { attachments: [{ id: 3, name: '今の画面.png', type: 'image', width: 900, height: 1600, bytes: 1, path: null }, { id: 4, name: '画像', type: 'file', path: '/work/画像', folder: true }, { id: 5, name: 'とても長い名前のファイルは、末尾が省略されるはずです.pdf', type: 'file', path: '/work/a.pdf', folder: false }, { id: 7, name: 'zsh', type: 'excerpt', source: 'terminal', uri: '', brief: 'npm ERR! code ELIFECYCLE', lines: 24, bytes: 900, note: 'このエラーを直して' }] },
    draft: '余白は、',
  },
  'chat-suggest': { items: asked },
  'chat-next': { items: asked, view: { suggestion: '同じ直しを、ログアウトの後の画面にも入れて、試験を足して', shelf: ['README の書き直し', 'ログの出し方を相談する'] } },
  'chat-secret': { items: asked, view: { phase: 'working', since: Math.floor(Date.now() / 1000) - 72, secrets: [{ id: 1, name: 'NPM_TOKEN', detail: 'パッケージを公開するのに使います' }], attachments: [{ id: 1, name: 'API_KEY', type: 'excerpt', source: 'secret', uri: 'file:///tmp/API_KEY', brief: 'API_KEY', lines: 3, bytes: 200, note: '' }] } },
  get 'chat-excerpt'() {
    return this['chat-attach'];
  },
  'chat-setup': { items: [], view: { title: '', phase: 'idle', options: [], problem: { kind: 'setup', detail: '会話の部品（@example/agent-acp 1.2.3、約 82MB）を npm から入れます。' } } },
};
const choice = (id, category, name, value, ...names) => ({ id, name, detail: '', category, value, picks: [value, ...names].map((name) => ({ value: name, name, detail: '' })) });
const chats = {
  async listen(_, within, hear) {
    const { view, draft = '' } = talks[scene];
    const commands = [['review', '変更を見直す', 'ブランチ'], ['compact', '会話を短くまとめる', ''], ['release-notes', '変更点をまとめる', '']].map(([name, detail, hint]) => ({ name, detail, hint }));
    // サブエージェントの中
    const items = within === null ? talks[scene].items : [{ type: 'user', text: 'ログインした後に元のページへ戻ることを確かめる試験を書いて、動かしてください。', attachments: [] }, tool('read', 'src/login.ts'), tool('edit', 'tests/login.spec.ts'), { type: 'agent', text: '試験を足しました。動かして確かめます。' }, tool('execute', 'npx playwright test login', 'in_progress')];
    hear({ start: { view: { agent: 'claude', title: 'ログイン後の戻り先を直す', phase: 'ready', since: null, options: [choice('mode', 'mode', '権限モード', '編集を許可', '計画'), choice('model', 'model', 'モデル', 'Opus', 'Sonnet'), choice('effort', 'thought_level', 'Effort', 'High', 'Low')], takes: { images: true, texts: true }, attachments: [], queue: [], held: null, asks: [], asked: [], subagents: [], secrets: [], suggestion: '', shelf: [], problem: null, can: { steer: true, fork: true, compact: true }, origin: null, born: 'fork', undo: false, next: null, briefing: false, quota: null, usage: null, ...view }, items: items.map((item, i) => ({ number: i + 1, item })), draft, commands } });
    return () => {};
  },
  items: async () => [],
  find: async () => talks[scene].items.map((item, i) => ({ number: i + 1, item })),
  branch: async () => 'fix/login-redirect',
  text: async () => 'npm ERR! code ELIFECYCLE\nnpm ERR! errno 1\nnpm ERR! web-app@1.0.0 test: `vitest run`\nnpm ERR! Exit status 1',
  image: async (_, id) => drawing(`<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 ${id === 1 ? 10 : 28}"><rect width="16" height="28" fill="steelblue"/><rect x="2" y="2" width="12" height="3" fill="white"/><circle cx="5" cy="8" r="1.5" fill="orange"/></svg>`),
  detail: async (_, number) => ({ content: talks[scene].items[number - 1]?.type === 'image' ? [{ type: 'image', mime: 'image/png', data: picture('#f5a25d', 240, 120).split(',')[1] }] : talks[scene].items[number - 1]?.kind === 'edit' ? [{ type: 'diff', path: '/work/web-app/src/login.ts', old: 'export async function login(query) {\n  await check(query);\n  redirect("/");\n}\n', new: 'export async function login(query) {\n  await check(query);\n  const next = safe(query.next) ?? "/";\n  redirect(next);\n}\n' }] : [], input: null, output: null }),
  wake: async () => {},
  plan: async () => ({
    files: [
      { path: 'src/login.ts', how: 'changed', outside: false },
      { path: 'src/next.ts', how: 'added', outside: false },
      { path: 'src/とても長い名前のフォルダ/戻り先を決める処理をまとめて置いておくための場所/redirect.test.ts', how: 'deleted', outside: false },
      { path: 'README.md', how: 'changed', outside: true },
      { path: 'assets/movie.mov', how: 'unsaved', outside: true },
    ],
    seen: '1',
    committed: true,
  }),
  list: async () => [
    { chat: 7, task: 1, tab: null, agent: 'claude', title: '開発サーバーが起動しない原因を調べて', updated: 1700000000, draft: false },
    { chat: 5, task: 1, tab: null, agent: 'claude', title: 'README を今の動きに合わせて直して', updated: 1690000000, draft: true },
  ],
};
const talked = { pane: { id: 1, kind: 'chat', number: 1, data: { chat: 1, agent: 'claude' } } };
const alone = { groups: [{ id: 100, root: talked, focused: 1 }, single(2)], active: 100 };
/** ファイルを 2 つ、横に並べる */
const beside = (...all) => ({ groups: [{ id: 100, root: { split: { id: 99, direction: 'right', ratio: 0.5, children: all.map((data, i) => ({ pane: { id: i + 1, kind: 'file', number: i + 1, data } })) } }, focused: 1 }], active: 100 });
const layout = {
  chat: alone,
  'chat-attach': alone,
  'chat-suggest': alone,
  'chat-next': alone,
  'chat-many': alone,
  'chat-excerpt': alone,
  'chat-secret': alone,
  'chat-work': alone,
  'chat-new': alone,
  'chat-rich': alone,
  'chat-find': alone,
  'chat-quota': alone,
  'chat-switched': alone,
  'chat-queue': alone,
  'chat-stopped': alone,
  'chat-rewound': alone,
  'chat-rewind': alone,
  'chat-subagents': alone,
  'chat-subagent': alone,
  'chat-setup': alone,
  'chat-question': alone,
  'chat-ask': { groups: [{ id: 100, root: { split: { id: 94, direction: 'right', ratio: 0.55, children: [talked, pane(3)] } }, focused: 1 }, single(2)], active: 100 },
  stopped: { groups: [single(1)], active: 101 },
  files: { groups: [single(1), single(2)], active: 101 },
  ports: { groups: [single(1), single(2)], active: 101 },
  'ports-stop': { groups: [single(1), single(2)], active: 101 },
  find: { groups: [single(1), single(2)], active: 101 },
  'quick-open': { groups: [single(1), single(2)], active: 101 },
  // 左にターミナル、右に開いたファイル
  file: { groups: [{ id: 100, root: { split: { id: 99, direction: 'right', ratio: 0.4, children: [pane(1), { pane: { id: 2, kind: 'file', number: 1, data: { path: 'src/greeting.ts', line: 4, turn: 1 } } }] } }, focused: 2 }, { id: 98, root: { pane: { id: 3, kind: 'file', number: 2, data: { path: 'README.md', preview: true } } }, focused: 3 }], active: 100 },
  'file-changes': { groups: [{ id: 100, root: { split: { id: 99, direction: 'right', ratio: 0.4, children: [pane(1), { pane: { id: 2, kind: 'file', number: 1, data: { path: 'src/greeting.ts', line: 4, turn: 1, changes: true } } }] } }, focused: 2 }, { id: 98, root: { pane: { id: 3, kind: 'file', number: 2, data: { path: 'README.md', preview: true } } }, focused: 3 }], active: 100 },
  'view-markdown': beside({ path: 'docs/guide.md' }, { path: 'docs/guide.md', mode: 'view' }),
  'view-table': beside({ path: 'data/items.csv' }, { path: 'docs/flow.mmd' }),
  split: { groups: [split, single(2), pair], active: 100 },
  symbols: { groups: [split, single(2), pair], active: 100 },
  theme: { groups: [split, single(2), pair], active: 100 },
  icons: { groups: [split, single(2), pair], active: 100 },
  status: { groups: [split, single(2), pair], active: 100 },
  background: { groups: [split, single(2), pair], active: 100 },
  zoom: { groups: [split, single(2)], active: 100 },
  'terminal-find': { groups: [split, single(2)], active: 100 },
  'terminal-menu': { groups: [split, single(2)], active: 100 },
  'tab-menu': { groups: [split, single(2)], active: 100 },
  'plugin-menu': { groups: [split, single(2)], active: 100 },
  'tab-list': { groups: [single(2), split, pair, ...[7, 8, 9, 10, 11, 12].map(single)], active: 100 },
  page: { groups: [{ id: 100, root: page, focused: 1 }], active: 100 },
  browser: { groups: [{ id: 100, root: web({ url: 'http://localhost:3000/login', title: 'ログイン' }), focused: 2 }], active: 100 },
  'browser-new': { groups: [{ id: 100, root: web(), focused: 2 }], active: 100 },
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
  'changes-notes': { groups: [single(1), diff()], active: 109 },
  'changes-message': { groups: [single(1)], active: 101 },
  'changes-find': { groups: [single(1), diff()], active: 109 },
  'changes-failed': { groups: [single(1)], active: 101 },
  history: { groups: [single(1), history()], active: 109 },
  'history-menu': { groups: [single(1), history()], active: 109 },
  'history-pick': { groups: [single(1), history()], active: 109 },
  'changes-inside': { groups: [single(1)], active: 101 },
  'no-tabs': { groups: [], active: null },
  'close-tab': { groups: [split, single(2)], active: 100 },
  hidden: { groups: [split, single(2)], active: 100 },
  arranged: { groups: [single(1)], active: 101 },
  agents: { groups: [single(1), single(2)], active: 101 },
  palette: { groups: [single(1)], active: 101 },
  quick: { groups: [single(1), single(2)], active: 101 },
}[['palette', 'quick'].find((group) => scene.split('-')[0] === group) ?? scene];
if (layout) workspace.task = 1;
if (['dialog', 'fold'].includes(scene)) workspace.project = 1;
if (scene.startsWith('making')) workspace.task = 1;
const running = [{ task: 1, pane: 2, number: 1, busy: true, command: 'claude', memory: 412e6, cpu: 0 }, { task: 2, pane: 3, number: 2, busy: false, command: null, memory: 6.4e6, cpu: 0 }];
const commands = ['split', 'status', 'symbols', 'icons', 'theme'].includes(scene) ? { 3: 'claude', 4: 'vim', 5: 'claude' } : {};
const front = { command: null, title: null, label: null, status: null, message: null };
/** 探す画面に出すタブ */
const opened = [
  { task: 1, pane: pane(1).pane, used: true, front: { ...front, command: 'claude', title: 'ログイン後のリダイレクトを直して、試験を足す', status: 'working' } },
  { task: 2, pane: pane(1).pane, used: true, front: { ...front, command: 'vim' } },
  { task: 3, pane: pane(1).pane, used: true, front: { ...front, command: 'claude', title: '調査', status: 'blocked' } },
];
const chatFronts = { 1: { title: { 'chat-new': null, 'chat-setup': null }[scene] === undefined ? 'ログイン後の戻り先を直す' : null, status: { chat: 'done', 'chat-work': 'working', 'chat-ask': 'blocked', 'chat-question': 'blocked' }[scene] ?? null } };
const statuses = ['status', 'symbols', 'theme'].includes(scene) || scene.startsWith('palette') ? [[1, 'working'], [2, 'blocked'], [3, 'done']] : scene === 'fold' ? [[1, 'blocked']] : [];
const active = [...statuses.map(([task, status]) => ({ task, pane: 1, command: 'claude', title: null, status, message: null })), ...(['arranged', 'archived', 'chosen', 'stop'].includes(scene) ? [{ task: 1, pane: 1, command: 'claude', title: null, status: null, message: null }, { task: 4, pane: 1, command: 'npm', title: null, status: null, message: null }, { task: 4, pane: 2, command: 'claude', title: null, status: 'blocked', message: null }] : [])];
if (inside) {
  const agent = (task, pane, status, title, more) => ({ task, pane, command: 'claude', agent: null, title, status, message: null, since: moment - 400, ...more });
  active.push(
    agent(1, 1, 'working', own('ログイン後のリダイレクトを直す', 'Fix the redirect after login')),
    agent(1, 2, 'blocked', own('調査', 'Research'), { command: null, agent: 'claude', message: own('コマンドの実行: npm test -- login', 'Run: npm test -- login'), since: moment - 20 }),
    agent(1, 3, null, null, { command: 'node' }),
    agent(1, 4, null, null),
    agent(1, 5, null, own('前に頼んだこと', 'Something from before')),
    agent(4, 1, 'done', own('試験を足す', 'Add tests'), { since: moment - 90000 }),
    agent(6, 1, 'error', null, { since: null }),
  );
}
const layouts = { tabs: async () => opened, statuses: async () => statuses, active: async () => active, running: async () => ((running[0].cpu += 260), running.map((one) => ({ ...one }))), layout: async () => layout, panesBusy: async () => true, paneCommands: async (_, panes) => panes.map((id) => commands[id] ?? null), paneFronts: async (_, panes) => panes.map((id) => ({ command: commands[id] ?? null, title: (scene === 'status' && { 3: 'ログイン後のリダイレクトを直して、試験を足す', 5: '調査' }[id]) || null, label: (scene === 'status' && { 3: '仕事', 5: '個人' }[id]) || null, status: ['status', 'symbols', 'icons', 'theme'].includes(scene) ? ({ 2: 'done', 3: 'working', 4: 'blocked', 5: 'error' }[id] ?? null) : null, message: null, ...(scene.startsWith('chat') ? chatFronts[id] : null) })) };
// よく使うコマンド。登録したものと、リポジトリに書いてあるもの
const written = {
  [own('開発サーバー', 'Dev server')]: { run: 'npm run dev' },
  [own('変更をレビュー', 'Review changes')]: { run: own('この枝の変更を見て、直したほうがよい所を挙げて。\n見た目の好みは、挙げなくてよい。', 'Look at the changes on this branch and list what should be fixed.\nLeave out matters of taste.'), to: 'claude.start' },
  'docker compose exec': { run: 'docker compose exec app ', to: 'insert' },
};
const shared = { name: own('初めの準備', 'Set up'), run: 'npm ci\nnpm run db:migrate\nnpm run seed -- --only=users', to: '', place: 'repository', allowed: false, problem: null };
const offered = [...Object.entries(written).map(([name, { run, to = '' }]) => ({ name, run, to, place: 'everywhere', allowed: true, problem: null })), shared];
const quicks = new Quicks({ list: async () => (['palette', 'quick'].includes(scene.split('-')[0]) ? offered : []) });
const settings = { config: { commands: written, browser: { search: 'https://www.google.com/search?q=%s', home: '', links: 'tab', link_menu: true, link_preview: false, automation: true, zoom: 100, profile: '', profiles: { 'A1': '仕事' } }, general: { language: 'system', confirm_close: true, check_updates: true, welcome: scene.startsWith('welcome') }, appearance: { theme: 'system', light_theme: scene === 'theme' ? 'colors.cream' : '', dark_theme: scene === 'theme' ? 'colors.blue-gray' : '', background_image: scene === 'background' ? '/work/山.jpg' : '', background_strength: 40, transparency: 0, zoom: 100, animation: false, dim_unused: true, tab_names: scene !== 'icons', status_marks: scene === 'symbols' ? 'symbol' : 'dot' }, chat: { follow_up: 'queue', continue_after_limit: true, continue_after_restart: false, suggest: true }, notifications: { blocked: true, done: true, error: true, active: 'app', inactive: 'system', sound: false, content: true, badge: false }, editor: { autosave: false, autosave_delay: 1000, wrap: true, whitespace: false, font: '', font_size: 0 }, files: { hidden: true, ignored: true }, changes: { tree: scene === 'changes-doing', split: scene === 'changes-split', wrap: true, spaces: true, tests: true, files: scene === 'changes-find', colors: scene === 'changes-find' ? 'blue-orange' : 'green-red', fetch: false, writer: '', message_style: 'recent', message_note: '' }, worktree: { create: true, base: '', place: '', prefix: '{user}/', tidy_days: 0 }, projects: { '/work/web-app': { worktree: { base: 'develop' }, browser: {} } }, terminal: { shell: '', shell_args: [], restore_screen: true, word_separators: '()', hide_pointer: false, font: '', font_size: 12, line_height: 1, padding: 8, cursor: 'block', cursor_blink: false, scrollback: 5000, shift_enter_newline: true, option_as_alt: false, yen_as_backslash: true, copy_on_select: false, paste_on_right_click: false, paste_on_middle_click: false, trim_indent_on_copy: false, program_can_copy: false }, tasks: { states: [], archive_after: 0 }, themes: scene.startsWith('settings-theme') ? { 'custom-1': { title: '夜の海', base: 'dark', colors: { panel: '#10202c', accent: '#f59e0b' } }, 'custom-2': { title: 'カスタム 2', base: 'light', colors: {} } } : {} }, error: null, background: scene === 'background' ? `data:image/svg+xml,${encodeURIComponent('<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 10"><rect width="16" height="10" fill="#f5a25d"/><path fill="#2b5876" d="M0 8l5-5 4 4 3-3 4 4v2H0z"/></svg>')}` : null, set: async () => {}, reload: async () => {} };
// 標準の値。文字の大きさだけ変えてあると、戻すボタンが出る
settings.usual = structuredClone(settings.config);
if (scene === 'settings-terminal') settings.usual.terminal.font_size = 13;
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
  ...[1, 2, 3, 4, 5, 6, 7, 8].map((number) => shortcut(`tab-${number}`, phrase('menu-window'), phrase('menu-tab-number', { number }), `⌘${number}`)),
  shortcut('claude.start', 'Claude Code', 'Claude Code', '⌃⇧C', { changed: true }),
  shortcut('claude.resume', 'Claude Code', own('Claude Code（会話を再開）', 'Claude Code (Resume)'), null),
];
// ほかのターミナルの設定。前の版では使われない
const found = (key, value) => ({ app: 'ghostty', title: 'Ghostty', key, value });
const sixteen = { black: '#21222c', red: '#ff5555', green: '#50fa7b', yellow: '#f1fa8c', blue: '#bd93f9', magenta: '#ff79c6', cyan: '#8be9fd', white: '#f8f8f2', bright_black: '#6272a4', bright_red: '#ff6e6e', bright_green: '#69ff94', bright_yellow: '#ffffa5', bright_blue: '#d6acff', bright_magenta: '#ff92df', bright_cyan: '#a4ffff', bright_white: '#ffffff' };
settings.importable = async () => [found('terminal.font', 'JetBrains Mono'), found('terminal.font_size', 13), found('terminal.cursor', 'bar'), found('terminal.option_as_alt', true), found('terminal.shell_args', ['--login', '-i']), found('themes.ghostty-dark', { title: 'Dracula', base: 'dark', colors: { panel: '#282a36', text: '#f8f8f2', ...sixteen } }), { app: 'kitty', title: 'Kitty', key: 'terminal.font_size', value: 12 }];
settings.setShortcut = () => Promise.reject(phrase('error-shortcut-taken', { keys: '⌘W', by: 'pane-close' }));
settings.environment = { list: async () => [{ name: 'API_KEY', value: 'op read op://dev/api/key', run: true }, { name: 'NODE_ENV', value: 'development', run: false }] };
/** 新しいキーを聞かれた回数 */
let keyed = 0;
const model = { key: 'model', title: own('モデル', 'Model'), detail: own('opus・sonnet・haiku など。空欄なら、Claude Code の設定に従います。', 'Such as opus, sonnet, or haiku. Leave blank to follow the settings of Claude Code.'), choices: [], project: true, value: 'opus', own: null };
const claude = { id: 'claude', programs: ['claude'], builtin: true, version: '1.0.0', author: '', name: 'Claude Code', detail: own('Claude Code を新しいタブで開きます。', 'Opens Claude Code in a new tab.'), enabled: true, problem: null, commands: [{ id: 'start', title: 'Claude Code', menu: 'tab-new', choices: null }], events: [], settings: [model, { ...model, key: 'mode', title: own('権限モード', 'Permission mode'), detail: '', choices: ['', 'plan'], value: '' }, { ...model, key: 'plan', title: own('計画から始める', 'Start with a plan'), detail: '', value: false }], themes: [], pages: [], sidebar: null };
const memo = { id: 'memo', programs: [], version: '0.3.0', author: 'example', name: own('メモ', 'Memo'), detail: own('思いついたことを、1 つのファイルに書き足します。', 'Adds what comes to mind to a single file.'), enabled: false, problem: null, commands: [], events: [], settings: [], themes: [], pages: [], sidebar: null };
const broken = { id: 'mine', programs: [], version: '', author: '', name: 'mine', detail: '', enabled: false, problem: 'TOML parse error at line 3, column 1', commands: [], events: [], settings: [], themes: [], pages: [], sidebar: null };
const colors = { ...memo, id: 'colors', builtin: true, version: '1.0.0', author: '', name: own('テーマ', 'Themes'), detail: own('設定の「表示」で選べるテーマです。', 'Themes you can choose under “Appearance” in Settings.'), themes: [{ id: 'blue-gray', title: own('ブルーグレー', 'Blue Gray'), base: 'dark', colors: { background: '#2e3440', panel: '#3b4252', raised: '#434c5e', text: '#eceff4', muted: '#aab4c5', line: '#4c566a', accent: '#88c0d0', blocked: '#ebcb8b', red: '#e0808a', yellow: '#ebcb8b' } }, { id: 'cream', title: own('クリーム', 'Cream'), base: 'light', colors: { background: '#eee8d5', panel: '#fdf6e3', raised: '#e4dcc4', text: '#3b4f56', muted: '#5a6f77', line: '#d9d0b6', accent: '#6cb4e8', done: '#6c7d00', red: '#c92a27', yellow: '#8f6b00' } }] };
const agents = { ...memo, id: 'agents', builtin: true, version: '1.0.0', author: '', name: own('そのほかのエージェント', 'Other Agents'), detail: own('この Mac に入っているエージェントを見つけて、メニューに出します。', 'Finds the agents installed on this Mac and adds them to the menus.'), enabled: true, agents: true };
const agent = (id, name, enabled) => ({ ...memo, id, parent: 'agents', builtin: true, version: '', author: '', name, detail: '', enabled });
const pick = (title, selected = false) => ({ title, selected, command: '', args: [] });
const row = (title, value, ratio, tone = null, mark = null, items = []) => ({ title, value, ratio, detail: '', tone, mark, items });
const rows = [row('Claude 5 時間', '42% ・ 14:30', 42, null, 70, [pick('仕事', true), pick('個人'), pick('詳しく見る')]), row('Claude 週', '81% ・ 1/3 9:00', 81, 'warning', 55, [pick('詳しく見る')]), row('Claude 週（とても長い名前のモデル）', '7% ・ 1/3 9:00', 7), row('Codex 5 時間', '100% ・ 16:05', 100, 'error'), row('Codex 週', '枠なし', null)];
const plugins = { writers: [claude], writer: () => claude, changers: [], taskActions: [{ plugin: 'editor', command: 'open', title: own('エディターで開く', 'Open in editor'), icon: null, picks: null }], all: [colors, claude], forAgents: [{ ...claude, icon: drawing('<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10"><circle cx="5" cy="5" r="4" fill="orange"/></svg>'), enabled: scene === 'welcome-again' }, { id: 'codex', name: 'Codex', icon: null, enabled: false }], pages: [], agents: [claude, { id: 'codex', name: 'Codex', icon: null }], searchers: [], sidebars: scene === 'rows' ? [{ id: 'usage', name: '使用量', settings: [], sidebar: { every: 60 } }, { id: 'broken', name: '天気', settings: [], sidebar: { every: 60 } }] : [], load: async () => {}, choices: {}, actionsOf: () => (scene === 'tab-menu' ? [{ title: own('会話を分岐', 'Fork Conversation'), icon: `data:image/svg+xml,${encodeURIComponent('<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10"><circle cx="5" cy="5" r="4" fill="orange"/></svg>')}` }] : []), starters: /^(new-task|making|changes|quick|palette|settings-quick)/.test(scene) ? [{ plugin: 'claude', command: 'claude.start', title: 'Claude Code', icon: null }] : [], launchers: /^(new-task|making)/.test(scene) ? [{ command: 'claude.start', plugin: 'claude', title: 'Claude Code', chat: false, prompt: true, optional: true }, { command: 'chat.claude', plugin: 'claude', title: 'Claude Code', chat: true, prompt: true, optional: false }] : [], isAgent: (command) => command === 'claude', carding: inside ? [{ id: 'reviews', cards: { every: 60 } }] : [], iconOf: (command) => (command === 'claude' && (inside || ['status', 'icons'].includes(scene)) ? `data:image/svg+xml,${encodeURIComponent('<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10"><circle cx="5" cy="5" r="4" fill="orange"/></svg>')}` : null), openers: scene === 'plugin-menu' || scene.startsWith('palette') ? [{ plugin: 'claude', command: 'start', picks: null, title: 'Claude Code', icon: `data:image/svg+xml,${encodeURIComponent('<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10"><circle cx="5" cy="5" r="4" fill="orange"/></svg>')}` }, { plugin: 'colors', command: 'pick', title: own('アイコンの無いもの', 'One without an icon'), icon: null, picks: [{ value: '', title: '', selected: false }, { value: 'a', title: own('仕事', 'Work'), selected: true }, { value: 'b', title: own('個人', 'Personal'), selected: false }] }] : [], askPicks: async () => {}, port: { cards: async () => [{ task: 1, text: '#128', detail: own('確認に通りました', 'All checks passed'), tone: 'done', url: 'https://example.com/128' }, { task: 6, text: '#131', detail: own('確認が落ちました', 'A check failed'), tone: 'error', url: null }], list: async () => [agents, agent('gemini', 'Gemini CLI', true), agent('kimi', 'Kimi Code', false), claude, colors, memo, broken], rows: async (id) => (id === 'usage' ? rows : Promise.reject({ key: 'error-plugin-failed', args: { command: '天気', detail: 'no network' } })) } };
const notices = [{ id: '1#a', status: null, title: own('セットアップが終わりました', 'Setup finished'), project: 'web-app', task: 'ログインを直す', detail: own('警告が 3 件あります。詳しくは、このタスクの 2 つ目のタブを見てください。', 'There are 3 warnings. See the second tab of this task for the details.') }, { id: '2.1', status: 'done', title: '', project: 'web-app', task: 'とても長い名前のタスクは、末尾が省略されるはずです', detail: 'claude' }, { id: '3.1', status: 'blocked', title: '', project: '日本語 フォルダ', task: 'second', detail: 'approve Bash: npm test' }];
/** メニューで選ばれた操作を受け取るもの */
const chosen = new Set();
const host = { onNoticeOpened: () => () => {}, onNotice: (act) => (['status', 'symbols', 'theme'].includes(scene) && notices.forEach(act), () => {}), version: async () => '0.0.0', wantedProject: async () => null, commandLink: async () => ({ path: `/usr/local/bin/${t('command-name')}`, ready: false, taken: false }), nextKeys: async () => (scene === 'settings-shortcuts-change' && !keyed++ ? 'cmd+w' : new Promise(() => {})), stopKeys() {}, composing() {}, act() {}, onMenu: (act) => (chosen.add(act), scene === 'worktrees' && setTimeout(act, 100, 'worktrees'), () => chosen.delete(act)), onDrop: () => () => {}, onDrag: (act) => (scene === 'project-drop' && setTimeout(act, 100, { x: 120, y: 300 }), () => {}), onChange: () => () => {} };
// サイドパネルのファイルの一覧。前の版では使われない
const entry = (path, more) => ({ path, name: path, folder: false, link: false, ignored: false, ...more });
const folder = (path, more) => entry(path, { folder: true, ...more });
const lists = {
  '': { entries: [folder('.github'), folder('node_modules', { ignored: true }), folder('src'), folder('テスト用の データ', { link: true }), entry('.env', { ignored: true }), entry('.gitignore'), entry('Cargo.toml'), entry('README.md'), entry('とても長い名前のファイルは、末尾が切れて、乗せると全部が見える.md')], more: 0 },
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
/** 種類ごとの、見本の中身 */
const samples = {
  'docs/guide.md': `---
title: 使い方
---

# はじめに

本文の **太字** と *斜体* と \`コード\` と [リンク](https://example.com)。

- [ ] これからすること
- [x] 済んだこと

| 名前 | 数 |
| --- | ---: |
| りんご | 3 |
| みかん | 12 |

## 書き方

\`\`\`ts
export const answer: number = 42; // 答え
\`\`\`

> 引用した文
`,
  'data/items.csv': `名前,数,メモ\nりんご,3,"赤い, 丸い"\nみかん,12,\nぶどう,5,とても長い説明は、列の幅で切れる。全部は、セルを開くと見える\n`,
  'docs/flow.mmd': 'graph TD\n  A[始め] --> B{選ぶ}\n  B -->|はい| C[終わり]\n  B -->|いいえ| A\n',
};
const texts = { read: async (_, path) => ({ text: path.endsWith('.ts') ? greeting : (samples[path] ?? '# 題\n'), format: { encoding: 'Shift_JIS', bom: false, crlf: true }, version: '1', size: 1, locked: null }), draft: async (_, path) => (path.endsWith('.ts') ? { path, text: greeting.replace('times = 3', 'times = 5'), format: { encoding: 'Shift_JIS', bom: false, crlf: true }, version: '0' } : null), draftPaths: async () => ['src/greeting.ts'], unsaved: async () => [], keepDraft: async () => {}, show: async () => {}, committed: async () => greeting.replace('times = 3', 'count: number').replace('length: times', 'length: count').replace('  // 日本語と英語が混ざった行\n', '') };
const documents = new Documents(texts, () => settings.config.editor);
const files = new Files({ list: async (_, folders) => folders.map((one) => lists[one] ?? null), marks: async () => ({ src: 'changed', 'src/lib.rs': 'changed', 'src/parser.rs': 'conflicted', 'README.md': 'added' }), watch: () => () => {}, folder: async () => '/work/web-app', draftPaths: async () => [], show: async () => {}, blame: async () => ({ commit: 'abcdef1234', author: 'example', time: 1_700_000_000, summary: 'あいさつを足す' }), symbols: async () => [], online: async () => false }, () => settings.config.files);
const hit = (line, text, word) => ({ line, column: text.indexOf(word) + 1, text, marks: [[text.indexOf(word), text.indexOf(word) + word.length]] });
const searches = new Searches({
  names: async () => ({ found: [{ text: 'src/greeting.ts', ignored: false, marks: [[4, 9]] }, { text: 'src/components/GreetingPanel.svelte', ignored: false, marks: [[15, 20]] }, { text: 'docs/テスト用の greeting.md', ignored: false, marks: [[11, 16]] }, { text: 'dist/greeting.js', ignored: true, marks: [[5, 10]] }], more: false }),
  closeNames() {},
  contents: async (_, query, act) => (act([{ path: 'src/greeting.ts', hits: [hit(4, 'export function greeting(name: string, times = 3): string {', 'greeting'), hit(9, 'export const again = greeting;', 'greeting')] }, { path: 'src/components/GreetingPanel.svelte', hits: [hit(12, "import { greeting } from '../greeting.ts'; // とても長い行は、末尾が切れる", 'greeting')] }]), { names: ['src/greeting.ts', 'docs/greeting.md'], more: false }),
  stop() {},
});
const panel = Object.assign(new SidePanel({ setPanel: async () => {} }), {});
if (scene === 'files') panel.show('files');
if (scene === 'view-markdown') panel.show('outline');
if (scene === 'find') {
  panel.show('search');
  searches.of(1).change({ text: 'greeting', folder: 'src', exclude: '*.test.ts' });
}
if (scene.startsWith('changes')) panel.show('changes');
if (scene.startsWith('ports')) panel.show('ports');
// 待ち受けているポート。前の版では使われない
const server = (port, command, tab, more) => ({ port, command, tab, url: `http://localhost:${port}`, shared: false, pid: port, ...more });
const servers = {
  list: async () => [
    server(3000, 'next', '2.1'),
    server(5173, 'vite', '1.2'),
    server(5432, 'postgres', null),
    server(7000, 'ControlCenter', null, { shared: true }),
    server(8080, 'とても長い名前のサーバーは、末尾が切れて、乗せるボタンに重ならない', '1.1', { shared: true }),
  ],
};
// ソース管理と差分
const doing = scene === 'changes-doing';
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
  top: '/work/web-app', prefix: '', branch: doing ? null : 'fix/login-redirect', head: '1234567890', upstream: doing ? null : { name: 'origin/fix/login-redirect', tip: '1', ahead: 2, behind: 1, rewritten: scene === 'changes-menu' }, base: { name: 'origin/main', ahead: 4, behind: 2 },
  doing: doing ? { operation: 'rebase', branch: 'fix/login-redirect', step: [2, 5] } : null, files: listed, more: 0, staged: 'x', remote: true, direct: false, next: doing ? null : 'commit',
};
const hunk = (old, now, title, ...lines) => ({ old, new: now, title, lines });
const patchOf = {
  'src/parser.rs': [hunk(8, 8, 'fn parse(text: &str) -> Vec<Token>', '     let mut tokens = vec![];', '+<<<<<<< HEAD', '     for part in text.split(\' \') {', '+=======', '+    for part in text.split_whitespace() {', '+>>>>>>> 空白が続いても読めるようにする', '         tokens.push(Token::new(part));', '     }', '     tokens')],
  'src/lib.rs': [hunk(12, 12, 'pub fn login(user: &User) -> Result<Session>', '     let session = Session::new(user);', '-    redirect("/home")', '+    redirect(session.next.unwrap_or("/home"))', ' }', ' '), hunk(40, 40, 'impl Session', '     /// 次に開く画面', '-    pub fn next(&self) -> &str {', '-        "/"', '+    pub fn next(&self) -> Option<&str> {', '+        // とても長い行は、折り返して、終わりまで見えるようにする。とても長い行は、折り返して、終わりまで見えるようにする。とても長い行は、折り返して、終わりまで見えるようにする', '+        self.next.as_deref()', '+    }', '     }', ' }', ' ')],
  'src/new.rs': [hunk(0, 1, '', '+fn main() {', '+\tprintln!("こんにちは");', '+}', '\\ No newline at end of file')],
  'docs/日本語 の名前.md': [hunk(1, 1, '', '-# 前の題', '+# 新しい題', ' ', ' 本文', ' ')],
  'src/main/java/Login.java': [hunk(0, 1, '', ...Array.from({ length: 12 }, (_, i) => `+  line ${i + 1};`))],
};
/** 「番号 親… | 名前… | 題」 */
const logged = [
  'a000000 a100000 | branch:fix/login-redirect | ログインの後の移り先を直す',
  'a100000 a200000 b100000 | remote:origin/fix/login-redirect | main を取り込む',
  'b100000 b200000 | branch:main remote:origin/main tag:v1.2.0 branch:release/2026-12 | 依存を新しくする',
  'a200000 a300000 | | 試験を足す',
  'c100000 b200000 | remote:origin/feat/とても長い名前のブランチは末尾が切れる | 題がとても長いコミットは、行の終わりで切れて、乗せると全部が見える。読むのは、下の詳細で足りる',
  'b200000 b300000 c200000 | | Merge pull request #12 from example/fix',
  'c200000 b300000 | | 使っていない設定を消す',
  'a300000 b300000 | | ログインの画面を分ける',
  'b300000 d000000 | tag:v1.1.0 | 版を 1.1.0 にする',
  ...Array.from({ length: 30 }, (_, i) => `d${String(i).padStart(6, '0')} ${i === 29 ? '' : `d${String(i + 1).padStart(6, '0')}`} | | 前のコミット ${i + 1}`),
].map((line, i) => {
  const [ids, refs, subject] = line.split('|').map((part) => part.trim());
  const [id, ...parents] = ids.split(' ');
  return { id, parents, author: i % 3 ? 'example' : 'とても長い名前の人', time: 1_798_000_000 - i * 7200, subject, refs: refs.split(' ').filter(Boolean).map((one) => ({ kind: one.slice(0, one.indexOf(':')), name: one.slice(one.indexOf(':') + 1) })) };
});
const difference = {
  read: async () => now,
  files: async (_, { kind }) => ({ from: 'index', to: 'work', files: kind === 'committed' ? [changed('committed', 'src/login.rs'), changed('committed', 'tests/login.rs', { kind: 'added' })] : listed.filter(({ area }) => area !== 'staged'), more: 0 }),
  patches: async (_, __, ___, all) => all.map(({ path }) => ({ hunks: patchOf[path] ?? [], binary: path.endsWith('.png'), cut: false, modes: null, version: path })),
  text: async () => null,
  fetchBehind: async () => {},
  image: async (_, at) => ({ url: drawing(`<svg xmlns="http://www.w3.org/2000/svg" width="96" height="64"><circle cx="${at === 'index' ? 32 : 60}" cy="32" r="24" fill="teal"/></svg>`), width: 96, height: 64 }),
  conflicts: async () => [{ line: 9, base: ["    for part in text.split(',') {"], mark: '1' }],
  commits: async () => [{ id: 'abcdef1234', parents: [], author: 'example', time: 0, subject: 'ログインの後の移り先を直す' }],
  branches: async () => [['fix/login-redirect', false, true], ['main', false, false], ['feat/とても長い名前のブランチは、末尾が切れて、乗せると全部が見える', false, false, '/work/web-app.worktrees/x'], ['origin/release', true, false]].map(([name, remote, current, elsewhere = null]) => ({ name, remote, current, elsewhere, time: 0, subject: '最後のコミットの題' })),
  discarded: async () => [{ id: '1', time: 0, paths: ['src/lib.rs', 'a'] }],
  message: async (_, id) => `${logged.find((one) => one.id === id)?.subject}\n\n外から来た next をそのまま使うと、ほかのサイトに移せてしまう。\n同じサイトの中だけに限る。`,
  history: async () => ({ head: 'a000000', branch: 'fix/login-redirect', commits: logged, more: true }),
  inside: async () => (scene === 'changes-inside' ? { all: ['api', 'web'], chosen: 'api' } : { all: [], chosen: '' }),
};
const changes = new ChangeStore(difference, files);
const diffs = new DiffStore(difference, () => true);
// 差分に付けたメモ。3 つ目は、付けた行が書き換えられたもの
const note = (id, line, text, more) => ({ id, path: 'src/lib.rs', old: false, from: line, to: line, quote: '', text, sent: null, ...more });
const notes = [note(1, 13, '外から来る値なので、同じサイトの中だけに限ってください。'), note(2, 41, 'ここは残してください。', { old: true, to: 42, sent: 1 }), note(3, 60, '名前を next_path にしてください。', { quote: 'fn next()', sent: 1 })];
const reviews = new ReviewStore({ read: async () => ({ base: null, branch: 'fix/login-redirect', draft: '', viewed: scene === 'changes-split' ? [] : ['assets/logo.png'], notes: scene === 'changes-notes' ? notes : [] }), act: async () => {}, places: async () => ({ 1: [13, 13], 2: [41, 42] }) }, () => {});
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
// プロジェクトを足す画面と、裏で取ってきているもの
const projects = new Projects({ usualPlace: async () => '/work', inside: async (folder) => (scene === 'new-task-many' ? ['api', 'tools/とても長い名前のリポジトリは、折り返すはずです', 'web'].map((name) => `${folder}/${name}`) : []) }, workspace);
if (scene === 'project-clone' || scene === 'project-new') projects.asking = { kind: scene.slice('project-'.length) };
if (scene === 'project-inside') projects.asking = { kind: 'inside', folder: '/work', inside: ['/work/api', '/work/tools/とても長い名前のリポジトリは、折り返すはずです', '/work/web-app'] };
if (scene === 'project-cloning') projects.clones = [{ id: 1, name: 'api', percent: 42, error: null }, { id: 2, name: 'とても長い名前のリポジトリ', percent: 0, error: { key: 'error-clone-refused' } }];

mount(App, { target: document.getElementById('app'), props: { app: { format: t, workspace, projects, settings, plugins, pages, files, documents, searches, changes, diffs, reviews, panel, updates, readings, quicks, layouts, terminals, servers, chats, host } } });
const called = { running: 'terminals', palette: 'palette', 'quick-open': 'file-open', 'welcome-again': 'welcome', 'quit-again': 'quit-again' }[scene.startsWith('palette') ? 'palette' : scene];
if (called) {
  // 2 秒で消える案内は、撮る直前に出す（shots.mjs の --virtual-time-budget）
  await wait(scene === 'quit-again' ? 5000 : 100);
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
// 書いてもらうボタンと、コミットの続きのメニュー。落ちたフックの出力と、直してもらうボタン
if (scene === 'changes-message') {
  await wait(300);
  document.querySelector(`aside [aria-label="${t('change-ship-more')}"]`)?.click();
} else if (scene === 'changes-failed') {
  changes.of(1).failure = { key: 'error-change-failed', args: { detail: 'src/lib.rs:12:5\n  error: unused variable: `user`\n\nhusky - pre-commit hook exited with code 1' } };
}
// コミットの欄に書き、メニューかダイアログを開く
if (scene.startsWith('changes') && scene !== 'changes-message') {
  await wait(300);
  const box = document.querySelector('aside textarea');
  if (box) box.value = 'ログインの後の移り先を直す';
  box?.dispatchEvent(new Event('input', { bubbles: true }));
  if (scene === 'changes-branch') document.querySelector('aside .branch')?.click();
  if (scene === 'changes-discard') document.querySelector(`aside [aria-label="${t('change-discard-all')}"]`)?.click();
  // ファイルの一覧を横に出し、差分の中を探す
  if (scene === 'changes-find') {
    [...chosen].forEach((act) => act('find'));
    await wait(100);
    const input = document.querySelector('[role="search"] input');
    if (input) input.value = 'NEXT';
    input?.dispatchEvent(new Event('input', { bubbles: true }));
  }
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
// 会話の長さを開く・会話の中を探す（さかのぼった所で、一番下へ戻るボタンも出る）
if (scene === 'chat-rich') {
  await wait(300);
  document.querySelector(`[aria-label^="${t('chat-context')}"]`)?.click();
}
if (scene === 'chat-find') {
  await wait(200);
  [...chosen].forEach((act) => act('find'));
  await wait(50);
  const input = document.querySelector('[role="search"] input');
  const enter = () => input.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', bubbles: true }));
  if (input) input.value = own('ログイン', 'ログイン');
  input?.dispatchEvent(new Event('input', { bubbles: true }));
  await wait(400);
  if (input) for (let i = 0; i < 6; i++) (enter(), await wait(60));
}
// 行のボタンにキーボードを移すか、ほかのアプリのものを終了するか確かめる
if (scene.startsWith('ports')) {
  await wait(300);
  const button = (name) => document.querySelector(`aside [aria-label="${t('ports-stop', { command: name })}"]`);
  if (scene === 'ports') button('vite')?.closest('li').querySelector('button').focus();
  else button('postgres')?.click();
}
// 履歴の 1 つを選ぶ。右クリックのメニューと、そこから開く確認
if (scene.startsWith('history')) {
  await wait(300);
  const row = document.querySelectorAll('[role="option"]')[2];
  row?.click();
  await wait(300);
  if (scene !== 'history') {
    row?.dispatchEvent(new MouseEvent('contextmenu', { bubbles: true, cancelable: true, clientX: 560, clientY: 120 }));
    await wait(200);
  }
  if (scene === 'history-pick') [...document.querySelectorAll('[role="menuitem"]')].find((one) => one.textContent.includes(t('history-pick')))?.click();
}
// 押すと、選べるものが出る
if (scene === 'rows') {
  await wait(100);
  document.querySelector('nav li > [popovertarget]')?.click();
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
  const page = { update: 'general', theme: 'appearance', 'theme-end': 'appearance', 'theme-remove': 'appearance', 'terminal-end': 'terminal', 'shortcuts-change': 'shortcuts', plugin: 'plugins', agents: 'plugins', language: 'general', tasks: 'general', import: 'terminal', pick: 'appearance', 'quick-edit': 'quick', settings: 'general' }[scene.replace(/^settings-(project-)?/, '')] ?? scene.replace(/^settings-(project-)?/, '');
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
  // ほかのターミナルの設定を取り込む確認
  if (scene === 'settings-import') [...document.querySelectorAll('dialog button')].find((button) => button.textContent.trim() === 'Ghostty')?.click();
  // 見本から選ぶ一覧
  if (scene === 'settings-pick') document.querySelector('dialog [aria-haspopup="dialog"]')?.click();
  // 言語を選ぶ一覧
  if (scene === 'settings-language') document.querySelector('dialog .row [aria-haspopup="listbox"]')?.click();
  // よく使うコマンドの編集
  if (scene === 'settings-quick-edit') {
    document.querySelector(`[aria-label="${t('settings-quick-menu', { name: own('変更をレビュー', 'Review changes') })}"]`)?.click();
    await wait(50);
    document.querySelector('[role="menu"]:popover-open button')?.click();
  }
  // 一覧から詳細を開く。前の版に無ければ、何もしない
  if (scene === 'settings-plugin') [...document.querySelectorAll('.item > button')].find((button) => button.textContent.includes('Claude'))?.click();
  if (scene === 'settings-agents') [...document.querySelectorAll('.item > button')].find((button) => button.textContent.includes(agents.name))?.click();
  // 作ったテーマの編集と、削除の確認
  if (scene.startsWith('settings-theme')) {
    document.querySelector(`[aria-label="${t('settings-theme-edit-name', { theme: '夜の海' })}"]`)?.click();
    await wait(300);
    if (scene !== 'settings-theme') document.querySelector('dialog .scroll')?.scrollTo(0, 9999);
    if (scene === 'settings-theme-remove') [...document.querySelectorAll('dialog button')].find((button) => button.textContent.trim() === t('settings-theme-remove-submit'))?.click();
  }
  if (scene === 'settings-tasks') document.querySelector('dialog .scroll')?.scrollTo(0, 200);
  // 行を押して、ほかの操作のキーを打った後
  if (scene === 'settings-shortcuts-change') [...document.querySelectorAll('dialog button')].find((button) => button.textContent.trim() === t('menu-quit-all'))?.click();
  if (['settings-terminal-end', 'settings-update'].includes(scene)) document.querySelector('dialog .scroll')?.scrollTo(0, 9999);
}

// 会話の、作業のまとまりと、変更の中身を開く
if (scene === 'chat') {
  await wait(300);
  [...document.querySelectorAll('.row > button[aria-expanded]')].at(-1)?.click();
  await wait(50);
  document.querySelector('.row li > button[aria-expanded]')?.click();
}

// 付けた文の中身と、コメントの欄を開いたところ。前の版では、何も起きない
if (scene === 'chat-excerpt') {
  await wait(300);
  [...document.querySelectorAll('.composer button')].find((button) => button.textContent.includes('zsh'))?.click();
}

// 同じ指示を送るエージェントを選ぶ。前の版では、何も起きない
if (scene === 'chat-many') {
  await wait(300);
  [...document.querySelectorAll('.composer [role^="menuitem"]')].find((item) => item.textContent.includes(t('chat-many')))?.click();
}

// 前の指示まで戻す前の確認
if (scene === 'chat-rewind') {
  await wait(300);
  document.querySelector(`[aria-label="${t('chat-rewind')}"]`)?.click();
}

// サブエージェントの中
if (scene === 'chat-subagent') {
  await wait(300);
  document.querySelector(`[aria-label="${t('chat-subagents')}"] button`)?.click();
}

// 会話の入力欄で、`/` を打ったところ。前の版では、何も起きない
if (scene === 'chat-suggest') {
  await wait(300);
  const input = document.querySelector('.composer textarea');
  input.focus();
  input.value = '/';
  input.dispatchEvent(new Event('input', { bubbles: true }));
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
if (scene === 'menu' || scene === 'remove') {
  await wait(100);
  const row = [...document.querySelectorAll('nav li')].at(-1);
  const { left, top } = row.getBoundingClientRect();
  row.querySelector('.task').dispatchEvent(new MouseEvent('contextmenu', { bubbles: true, clientX: left + 100, clientY: top + 20 }));
  await wait(50);
  if (scene === 'remove') [...document.querySelectorAll('[role="menu"] button')].find((button) => button.textContent.trim() === t('task-remove'))?.click();
}

// 1 つ目のタスクを、worktree に移す画面
if (scene === 'move-out') {
  await wait(100);
  const row = document.querySelector('[data-task="1"]');
  const { left, top } = row.getBoundingClientRect();
  row.querySelector('.task').dispatchEvent(new MouseEvent('contextmenu', { bubbles: true, clientX: left + 100, clientY: top + 20 }));
  await wait(50);
  [...document.querySelectorAll('[role="menu"] button')].find((button) => button.textContent.trim() === t('task-move-out'))?.click();
}

// タブのメニューと、横に開く一覧。前の版に無ければ、メニューだけ
if (scene === 'tab-menu') {
  await wait(100);
  const { left, top } = document.querySelector('.tab').getBoundingClientRect();
  document.querySelector('.tab').dispatchEvent(new MouseEvent('contextmenu', { bubbles: true, clientX: left + 40, clientY: top + 12 }));
  await wait(50);
  document.querySelector('[role="menu"]:popover-open button[popovertarget]')?.click();
}

// 「+」の隣の、プラグインのメニューと、横に開く選択肢。前の版に無ければ、メニューだけ
if (scene === 'plugin-menu') {
  await wait(100);
  document.querySelector(`[aria-label="${t('tab-new-other')}"]`)?.click();
  await wait(50);
  document.querySelector('[role="menu"]:popover-open button[popovertarget]')?.click();
}

// よく使うコマンドの一覧と、リポジトリのものを初めて動かすときの確認
if (scene === 'quick-menu') {
  await wait(200);
  document.querySelector(`.title-row [aria-label="${t('quick-title')}"]`)?.click();
}
if (scene === 'quick-allow-long') shared.run = Array.from({ length: 40 }, (_, i) => `echo ${i + 1}`).join('\n');
if (scene.startsWith('quick-allow')) void quicks.start(1, shared.name);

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
if (scene === 'fold') document.querySelector('nav [aria-expanded="true"]')?.click();
if (scene === 'search') {
  const input = document.querySelector('nav input');
  if (input) input.value = 'second';
  input?.dispatchEvent(new Event('input', { bubbles: true }));
}

// タスクのメニュー。前の版では、上の「menu」と同じ形で開く
const openMenu = async (row) => {
  const { left, top } = row.getBoundingClientRect();
  row.dispatchEvent(new MouseEvent('contextmenu', { bubbles: true, clientX: left + 100, clientY: top + 20 }));
  await wait(50);
};
const pickItem = (key) => [...document.querySelectorAll('[role="menuitem"]')].find((item) => item.textContent.trim() === t(key))?.click();
// 2 つを選んで、右クリック。横の一覧（状態）も開く
if (scene === 'chosen') {
  await wait(100);
  for (const id of [2, 4 + 4]) document.querySelector(`[data-task="${id}"] button`)?.dispatchEvent(new MouseEvent('click', { bubbles: true, metaKey: true }));
  await wait(50);
  const row = document.querySelector('[data-task="2"]');
  if (row) await openMenu(row);
  [...document.querySelectorAll('[role="menuitem"][popovertarget]')].find((item) => item.textContent.trim() === t('task-state'))?.click();
}
// メモ・日時の指定・ターミナルを止める確認
if (['note', 'snooze', 'stop'].includes(scene)) {
  await wait(1200);
  const row = document.querySelector('[data-task="1"]');
  if (row) await openMenu(row);
  pickItem({ note: 'task-note', snooze: 'task-snooze-pick', stop: 'task-stop' }[scene]);
}

// カードに乗せたとき・一覧の見せ方のメニュー・「?」のメニュー
if (scene === 'details') {
  await wait(1200);
  dispatchEvent(new PointerEvent('pointermove', { clientX: 1, clientY: 1 }));
  document.querySelector('[data-task="1"]')?.dispatchEvent(new PointerEvent('pointerover', { bubbles: true, clientX: 100, clientY: 150 }));
}
if (scene === 'view-menu') {
  await wait(300);
  document.querySelector(`[aria-label="${t('view-menu')}"]`)?.click();
  await wait(50);
  [...document.querySelectorAll('[role="menuitem"][popovertarget]')].find((item) => item.textContent.trim() === t('view-items'))?.click();
}
if (scene === 'help') {
  await wait(100);
  document.querySelector(`[aria-label="${t('help-menu')}"]`)?.click();
}

// タスクを片付けたすぐ後。前の版に無ければ、何もしない
if (scene === 'arranged') {
  await wait(100);
  document.querySelector('[data-task="1"] .tool button')?.click();
}

// 乗せたときの説明
if (scene === 'tooltip') {
  await wait(100);
  document.querySelector(`nav button[aria-label="${t('project-add')}"]`)?.dispatchEvent(new PointerEvent('pointerover', { bubbles: true }));
}

// 取り込み済みのものと、変更のあるものを選ぶ
if (scene === 'worktrees') {
  await wait(300);
  document.querySelectorAll('dialog [role="checkbox"]')[3]?.click();
  [...document.querySelectorAll('dialog button')].find((button) => button.textContent.trim() === t('worktrees-pick', { count: 2 }))?.click();
}

// プロジェクトの足し方のメニュー
if (scene === 'project-add') {
  await wait(100);
  document.querySelector(`nav button[aria-label="${t('project-add')}"]`)?.click();
}

// 新しいタスクで、エージェントと指示を決め、詳細を開く。branch は、ベースの候補も。used は、もう使っているブランチの続き。agent は、エージェントの設定。many は、中にいくつものリポジトリがあるもの
if (scene.startsWith('new-task')) {
  workspace.view.change({ starter: 'claude.start' });
  workspace.draft.prompt = 'ログインした後に、元のページへ戻らない。\n原因を調べて直し、試験を足して。';
  await wait(100);
  document.querySelector(`nav button[aria-label="${t('task-new')}"]`).click();
  await wait(100);
  [...document.querySelectorAll('dialog [aria-expanded="false"]:not([role])')].at(scene === 'new-task-agent' ? 0 : -1)?.click();
  await wait(100);
  const base = document.querySelector('dialog [role="combobox"]');
  if (scene === 'new-task-branch') base?.click();
  if (scene === 'new-task-used' && base) {
    base.value = 'fix/login';
    base.dispatchEvent(new Event('input', { bubbles: true }));
    base.blur();
    await wait(50);
    [...document.querySelectorAll('dialog [role="switch"]')].at(-1)?.click();
  }
}

// 探す画面に打ったところと、選んだものの続きを選ぶところ。前の版に無ければ、何もしない
if (['palette-typed', 'palette-none', 'palette-inside'].includes(scene)) {
  await wait(300);
  const input = document.querySelector('dialog input');
  if (input) input.value = { 'palette-typed': own('タ', 'ta'), 'palette-none': '>zzz', 'palette-inside': own('アイコンの', 'without') }[scene];
  input?.dispatchEvent(new Event('input', { bubbles: true }));
  await wait(50);
  if (scene === 'palette-inside') input?.form.requestSubmit();
}

// 探す画面で、⌘ を押している間
if (scene === 'palette-numbers') {
  await wait(300);
  document.querySelector('dialog input')?.dispatchEvent(new KeyboardEvent('keydown', { key: 'Meta', metaKey: true, bubbles: true }));
}

// 新しいタスクのダイアログで、作る先の一覧を開く
if (scene === 'select') {
  await wait(100);
  document.querySelector(`nav button[aria-label="${t('task-new')}"]`).click();
  await wait(50);
  document.querySelector('dialog [aria-haspopup="listbox"]')?.click();
}
