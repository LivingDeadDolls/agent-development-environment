import assert from 'node:assert/strict';
import { after, test } from 'node:test';
import { fileURLToPath } from 'node:url';
import { createServer } from 'vite';
import { FIRST_VIEW } from '../domain/workspace.ts';

/** 部品を 1 つだけ描く場面。開くまで出ないもの（ダイアログなど）を描くため。 */
const SCENE = '/src/scene.svelte';
const scene = {
  name: 'scene',
  enforce: 'pre' as const,
  resolveId: (id: string) => (id === SCENE ? SCENE : undefined),
  load: (id: string) =>
    id === SCENE
      ? `<script>
           import { provideApp } from '/src/app/context.ts';
           let { app, Part, props } = $props();
           provideApp(app);
         </script>
         <Part {...props} />`
      : undefined,
};

const vite = await createServer({
  plugins: [scene],
  root: fileURLToPath(new URL('../..', import.meta.url)),
  server: { middlewareMode: true, ws: false },
  appType: 'custom',
  logLevel: 'error',
  // Node に任せると CommonJS 版が読まれ、名前付きの import が失敗する
  ssr: { noExternal: [/^@xterm\//] },
});
after(() => vite.close());

/** 文言の表から来た文に付ける印。印の無い文字が画面に残っていたら、直書きか、文言を通していない値。 */
const mark = (key: string) => `⟦${key}⟧`;
const ATTRIBUTES = /\s(?:title|data-tooltip|aria-label|aria-description|placeholder|alt)="([^"]*)"/g;

function untranslated(html: string): string[] {
  const attributes = [...html.matchAll(ATTRIBUTES)].map((m) => m[1]);
  // <kbd> はキーの名前（⌘T など）で、訳さない
  const texts = html.replace(/<!--.*?-->|<kbd.*?<\/kbd>/gs, '').split(/<[^>]*>/);
  // 描画すると記号は &lt; や &amp; になる
  return [...texts, ...attributes].map((s) => s.replace(/⟦[^⟧]*⟧|&#?\w+;/g, '').trim()).filter((s) => /\p{L}/u.test(s));
}

test('画面の文字がすべて文言の表から来ている', async () => {
  const { render } = await vite.ssrLoadModule('svelte/server');
  const { default: App } = await vite.ssrLoadModule('/src/App.svelte');
  const { Workspace } = await vite.ssrLoadModule('/src/app/workspace.svelte.ts');
  const { default: Scene } = await vite.ssrLoadModule(SCENE);
  const terminal = { shell_args: [], font: '', font_size: 1 };
  const row = { path: '1', name: '1', folder: false, link: true, ignored: false, depth: 0, open: false };
  const file = { path: '1', document: { text: null, format: { encoding: '1', bom: true, crlf: true }, locked: 'binary' }, conflict: null, against: null, error: { key: 'error-file-failed' } };
  const tree = { rows: ['added', 'changed', 'conflicted'].map((mark) => ({ ...row, mark })).concat({ ...row, mark: null, more: 2 }), current: '1' };
  const settings = {
    config: {
      general: {},
      appearance: { theme: 'system', background_image: '/1' },
      notifications: {},
      chat: { follow_up: 'steer', suggest: true },
      browser: { profiles: { 1: '1' }, profile: '', search: '1', links: 'tab' },
      changes: { tree: false, split: false, wrap: true, spaces: true, tests: true, files: false, colors: 'green-red', fetch: false, writer: '', message_style: 'recent', message_note: '1' },
      plugins: { enabled: [] },
      worktree: { create: true, base: '', place: '', prefix: '', tidy_days: 0 },
      projects: {},
      terminal,
      tasks: { states: [], archive_after: 0 },
      themes: { 1: { title: '1', base: 'dark', colors: {} } },
      commands: { 1: { run: '1' } },
    },
    error: { key: 'error-settings' },
  };
  /** 標準の値。言語と、ブランチ名の先頭だけが違うので、その 2 つに戻すボタンが出る。並び（状態の名前）は、同じ中身なら出ない */
  const usual = { ...settings.config, general: { language: 'en' }, terminal: { ...terminal, shell_args: [] }, worktree: { ...settings.config.worktree, prefix: '1' }, tasks: { states: [], archive_after: 0 } };
  // 1 行に 1 つ（ほかの作業と、同じ行を直さないように）
  const app = (state: object, updates: object = {}, more: object = {}) => ({
    ...more,
    format: mark,
    workspace: Object.assign(new Workspace({ openTask: async () => {} }), state),
    projects: { clones: [{ id: 1, name: '1', percent: 1, error: null }], asking: null, choosing: false, port: {} },
    plugins: { all: [{ themes: [] }], pages: [], sidebars: [], carding: [], agents: [{ id: '1', name: '1', icon: null }], forAgents: [{ id: '1', name: '1', icon: null, enabled: true }], iconOf: () => null, actionsOf: () => [], openers: [{ plugin: '1', command: '2', title: '3' }], writers: [{ id: '1', name: '1' }], writer: () => ({ id: '1', name: '1' }), changers: [{ plugin: '1', command: '2', title: '3', icon: null }], starters: [{ plugin: '1', command: '1.2', title: '2', icon: null }], launchers: [{ command: '1.2', plugin: '1', title: '3', chat: false, prompt: true, optional: true }, { command: 'chat.1', plugin: '1', title: '3', chat: true, prompt: true, optional: false }] },
    settings: { ...settings, usual },
    panel: { open: true, width: 1, view: 'files', order: [], hidden: [], data: () => null },
    files: { tree: () => tree, follow: () => () => {} },
    pages: { holes: [], savings: [], of: (_: string, page: object) => page, port: {}, ...(more as { pages?: object }).pages },
    updates: { possible: true, port: {}, ...updates },
    readings: { all: new Map() },
    quicks: { all: [{ name: '1', run: '1', to: '1.2', place: 'repository', allowed: false, problem: null }], asking: null },
    layouts: {},
    terminals: {},
    chats: {},
    host: {
      version: async () => '1',
      commandLink: async () => ({ path: '1', ready: false, taken: false }),
      onNoticeOpened: () => () => {},
      onNotice: () => () => {},
    },
  });
  // ファイルを直す・探す画面
  const hit = { line: 1, column: 1, text: '1', marks: [[0, 1]] };
  const search = { query: { text: '1', folder: '1', include: '1', exclude: '', ignored: false }, rows: [{ kind: 'names', path: '', count: 1, open: true }, { kind: 'name', path: '1' }, { kind: 'file', path: '1/2', count: 1, open: true }, { kind: 'hit', path: '1/2', hit }], count: { lines: 1, files: 1 }, current: 0, more: true, error: { key: 'error-search-regex' } };
  Object.assign(tree, { selected: new Set(), chosen: [] });
  Object.assign(settings.config, { projects: {}, editor: { autosave: true, autosave_delay: 1, font: '', font_size: 0 }, files: { hidden: true, ignored: false } });
  const withFiles = (one: ReturnType<typeof app>) => ({ reviews: { of: () => ({ now: { notes: [] }, port: {}, task: 1 }) }, changes: { of: () => ({ port: {} }) }, ...one, files: { ...one.files, port: { draftPaths: async () => ['1'], folder: async () => '/1' } }, searches: { of: () => search, port: { closeNames: () => {} } }, documents: { isDirty: () => true, loadDrafts: async () => {}, prune: () => {}, open: () => file } });
  const drawn = async (component: unknown, props: object): Promise<string> => {
    const { head, body } = await render(component, { props });
    assert.deepEqual(untranslated(head + body), []);
    return body;
  };
  const draw = (state: object, config: object = {}) => {
    const all = withFiles(app(state));
    return drawn(App, { app: { ...all, settings: { ...all.settings, error: null, config: { ...all.settings.config, ...config } } } });
  };
  const drawPart = async (path: string, props: object, state: object = { canHaveWorktrees: () => true }, updates?: object, more?: object) => drawn(Scene, { app: withFiles(app(state, updates, more)), Part: (await vite.ssrLoadModule(path)).default, props });
  // 名前は利用者のデータなので、文字ではなく数字にして見分ける
  const board = { projects: [{ id: 1, name: '1', path: '/1', folder_name: '1', icon: null, group: '' }], tasks: [{ id: 2, project: 1, title: '2', folder: null, making: null, pinned: false, archived: null, snoozed: null, unread: true, muted: true, state: 'in-review', note: '', active: 0, parent: null, by_cli: false, auto: false }] };
  assert.match(await draw({ error: { key: 'error-store-in-use' } }), /^(?!.*⟦project-add⟧).*⟦error-store-in-use⟧/s);
  assert.match(await draw({}), /⟦help-menu⟧.*⟦help-shortcuts⟧.*⟦help-update⟧.*⟦settings-open⟧.*⟦project-add⟧.*⟦terminal-no-project⟧/s);
  assert.match(await draw({}), /⟦settings-open⟧.*⟦project-add⟧.*⟦menu-project-clone⟧.*⟦menu-project-new⟧.*⟦project-cloning⟧.*⟦project-clone-stop⟧.*⟦project-drop⟧.*⟦terminal-no-project⟧/s);
  assert.match(await draw({}, { general: { welcome: true } }), /⟦welcome-title⟧.*⟦welcome-project-detail⟧.*⟦welcome-project-choose⟧.*⟦welcome-agent-detail⟧.*⟦welcome-skip⟧.*⟦welcome-task⟧/s);
  assert.doesNotMatch(await draw({ board }, { general: { welcome: true } }), /⟦welcome-title⟧/, '前から使っている人には出さない');
  assert.match(await drawPart('/src/features/welcome/WelcomeDialog.svelte', {}, { board }), /⟦welcome-done⟧.*⟦dialog-close⟧/s);
  assert.match(await draw({ board: { ...board, tasks: [] } }), /⟦terminal-no-task⟧/);
  assert.match(await draw({ board }), /⟦terminal-none⟧.*⟦panel-label⟧.*⟦panel-files⟧.*⟦panel-no-task⟧.*⟦panel-close⟧/s);
  assert.match(await draw({ error: { key: 'error-store-failed' } }), /⟦terminal-none⟧/);
  assert.match(await drawPart('/src/features/sidebar/StopDialog.svelte', { tasks: board.tasks, programs: ['1'] }), /⟦task-stop-title⟧.*⟦task-stop-detail⟧.*⟦task-running⟧.*⟦task-stop-submit⟧/s);
  assert.match(await drawPart('/src/features/sidebar/NoteDialog.svelte', { task: board.tasks[0] }), /⟦task-note-title⟧.*⟦task-note-label⟧.*⟦task-note-submit⟧/s);
  assert.match(await drawPart('/src/features/sidebar/SnoozeDialog.svelte', {}), /⟦task-snooze-title⟧.*⟦task-snooze-time⟧.*⟦task-snooze⟧/s);
  const { taskMenu } = await vite.ssrLoadModule('/src/features/sidebar/task-menu.ts');
  const menuOf = (more: object, times = 1) => taskMenu(mark, Array.from({ length: times }, () => ({ ...board.tasks[0], ...more })), { all: [{ ...board.tasks[0], id: 8, title: '8' }], isNew: () => false, states: [], folderOf: () => '', isLoose: () => true, own: () => [] }, {});
  const taskItems = (more: object, times?: number) => drawPart('/src/components/MenuList.svelte', { id: '1', label: '1', items: menuOf(more, times) });
  assert.match(await taskItems({}), /⟦task-pin⟧.*⟦task-archive⟧.*⟦task-snooze⟧.*⟦task-snooze-pick⟧.*⟦task-state⟧.*⟦task-state-none⟧.*⟦task-parent⟧.*⟦task-parent-none⟧.*⟦task-unread⟧.*⟦task-unmute⟧.*⟦task-look⟧.*⟦task-rename⟧.*⟦task-note⟧.*⟦task-move-out⟧.*⟦task-promote⟧.*⟦task-copy-number⟧.*⟦task-stop⟧.*⟦task-remove⟧/s);
  assert.match(await taskItems({ archived: 1, muted: false }), /^(?!.*⟦task-snooze⟧).*⟦task-restore⟧.*⟦task-mute⟧/s);
  assert.match(await taskItems({ snoozed: 1 }), /⟦task-wake⟧.*⟦task-archive⟧/s);
  assert.match(await taskItems({ id: 1, parent: 8 }), /^(?!.*⟦task-choose-children⟧).*⟦task-parent⟧/s);
  assert.match(await taskItems({ pinned: true }, 2), /^(?!.*⟦task-rename⟧).*⟦task-unpin⟧/s);
  assert.match(await drawPart('/src/features/sidebar/CloneRow.svelte', { clone: { id: 1, name: '1', percent: 1, error: { key: 'error-clone-refused' } } }), /⟦dialog-close⟧.*⟦error-clone-refused⟧.*⟦task-retry⟧/s);
  assert.match(await drawPart('/src/features/add-project/CloneDialog.svelte', {}), /⟦project-clone⟧.*⟦project-url⟧.*⟦project-url-example⟧.*⟦project-place⟧.*⟦project-place-choose⟧.*⟦project-folder-name⟧.*⟦project-folder-name-usual⟧.*⟦project-clone-submit⟧/s);
  assert.match(await drawPart('/src/features/add-project/NewProjectDialog.svelte', {}), /⟦project-new⟧.*⟦project-folder-name⟧.*⟦project-folder-name-example⟧.*⟦project-place⟧.*⟦project-repository⟧.*⟦task-create⟧/s);
  assert.match(await drawPart('/src/features/add-project/InsideDialog.svelte', { folder: '/1', inside: ['/1/2', '/1/3'] }), /⟦project-add⟧.*⟦project-inside-separate⟧.*⟦project-inside-none⟧.*⟦project-add-submit⟧/s);
  assert.match(await drawPart('/src/features/worktrees/WorktreesDialog.svelte', {}, { port: { worktrees: async () => [] } }), /⟦worktrees-title⟧.*⟦worktrees-loading⟧.*⟦dialog-close⟧/s);
  assert.match(await drawPart('/src/features/sidebar/MoveOutDialog.svelte', { task: board.tasks[0] }, { board }), /⟦task-move-out-title⟧.*⟦task-move-out-detail⟧.*⟦task-base⟧.*⟦task-branch⟧.*⟦task-move-out-submit⟧/s);
  const newTask = (state: object = {}) => drawPart('/src/features/new-task/NewTaskDialog.svelte', { project: board.projects[0] }, { board, canHaveWorktrees: () => true, ...state });
  assert.match(await newTask(), /⟦task-project⟧.*⟦task-agent⟧.*⟦task-agent-none⟧.*⟦task-title⟧.*⟦task-title-example⟧.*⟦task-worktree⟧.*⟦task-details⟧.*⟦task-create⟧/s);
  assert.match(await newTask({ view: { now: { starter: '1.2' } } }), /⟦task-agent-chat⟧.*⟦task-title-from-prompt⟧.*⟦task-prompt⟧.*⟦task-prompt-example⟧.*⟦task-agent-options⟧/s);
  const making = (making: object, folder: string | null = null) => draw({ board: { ...board, tasks: [{ ...board.tasks[0], folder, making: { plan: { place: { kind: 'project' }, launch: null }, step: null, error: null, ...making } }] }, task: 2 });
  const fresh = { place: { kind: 'new', branch: '', base: '' }, launch: { command: '1.2', prompt: '' } };
  assert.match(await making({ plan: fresh, step: 'create' }), /⟦task-making⟧.*⟦task-step-fetch⟧.*⟦tab-working⟧.*⟦task-step-create⟧.*⟦task-step-start⟧.*⟦dialog-cancel⟧.*⟦panel-making⟧/s);
  assert.match(await making({ plan: { ...fresh, place: { kind: 'project' } }, step: 'start' }, '/3'), /⟦task-step-create⟧.*⟦task-step-start⟧.*⟦task-skip-start⟧/s);
  assert.match(await making({ plan: fresh, error: { key: 'error-worktree-failed' } }), /⟦task-making-stopped⟧.*⟦error-worktree-failed⟧.*⟦task-remove-submit⟧.*⟦task-skip-worktree⟧.*⟦task-retry⟧/s);
  assert.match(await making({}), /⟦task-making-interrupted⟧.*⟦task-skip-start⟧/s);
  assert.match(await draw({ board, task: 2, error: { key: 'error-task-unknown' } }), /⟦sidebar-search⟧.*⟦project-add⟧.*⟦project-add-folder⟧.*⟦menu-project-clone⟧.*⟦task-new⟧.*⟦project-fold⟧.*⟦project-remove⟧.*⟦task-archive-named⟧.*⟦task-menu⟧.*⟦panel-files⟧.*⟦panel-search⟧.*⟦file-new⟧.*⟦folder-new⟧.*⟦file-tools⟧.*⟦file-show-hidden⟧.*⟦file-collapse⟧.*⟦file-tree⟧.*⟦file-mark-added⟧.*⟦file-mark-letter-changed⟧.*⟦file-mark-conflicted⟧.*⟦file-tree-more⟧.*⟦error-task-unknown⟧/s);
  // ほかの段と、整理のすぐ後の知らせ
  const [task] = board.tasks;
  const arranged = { ...board, tasks: [{ ...task, pinned: true }, { ...task, id: 3, archived: 1 }, { ...task, id: 4, snoozed: 0 }, { ...task, id: 5, snoozed: 1 }] };
  assert.match(await draw({ board: arranged, view: { now: { ...FIRST_VIEW, folds: { archived: false, snoozed: false } } } }), /⟦sidebar-hide⟧.*⟦sidebar-pinned⟧.*⟦task-unread-mark⟧.*⟦task-state-in-review⟧.*⟦task-muted-mark⟧.*⟦sidebar-snoozed⟧.*⟦task-snoozed-until⟧.*⟦task-snoozed-open⟧.*⟦sidebar-archived⟧.*⟦task-restore-named⟧/s);
  assert.match(await draw({ view: { now: { ...FIRST_VIEW, hidden: true } } }), /⟦sidebar-show⟧/);
  // まとめ方と、カードに出すもの
  const grouped = (now: object, more: object = {}) => draw({ board: { projects: [{ ...board.projects[0], group: '9' }], tasks: [{ ...task, state: '' }, { ...task, id: 3, parent: 2 }] }, view: { now: { ...FIRST_VIEW, ...now } }, ...more });
  assert.match(await grouped({}), /⟦view-menu⟧.*⟦view-group⟧.*⟦view-group-state⟧.*⟦view-sort-attention⟧.*⟦view-filter-mine⟧.*⟦view-items⟧.*⟦view-item-ports⟧.*⟦view-compact⟧.*⟦view-unfold-all⟧.*⟦project-group-rename⟧.*⟦project-group-dissolve⟧.*⟦project-group-new⟧.*⟦project-group-leave⟧.*⟦project-hide⟧.*⟦task-children⟧/s);
  assert.match(await grouped({ group: 'state', filters: ['worktree'] }, { task: 2 }), /⟦view-filtering⟧.*⟦view-filter-clear⟧.*⟦sidebar-no-state⟧/s);
  assert.match(await grouped({ group: 'none' }), /⟦sidebar-all⟧/);
  assert.match(await drawPart('/src/features/sidebar/GroupDialog.svelte', { projects: board.projects }), /⟦project-group-title⟧.*⟦project-group-label⟧.*⟦project-group-submit⟧/s);
  assert.match(await drawPart('/src/features/sidebar/StopPortDialog.svelte', { port: { task: 2, pane: 1, pid: 1, port: 2, program: '3' } }), /⟦port-stop-title⟧.*⟦port-stop-detail⟧.*⟦port-stop-submit⟧/s);
  const agent = { task: 2, pane: 1, command: '1', agent: null, title: '3', status: 'blocked', message: '4', since: 0 };
  const live = { now: 0, statusOf: () => null, isNew: () => false, programsOf: () => [], agentsOf: () => [agent, { ...agent, pane: 2, status: null }], nameOf: () => '1', iconOf: () => null, branchOf: () => '5', portsOf: () => [{ pid: 1, port: 6, program: '7' }], cardsOf: () => [{ text: '8', detail: '', tone: null, url: '9' }] };
  const acts = { isStop: () => true, isChosen: () => false, marksOf: () => ({}), renaming: () => null };
  const everything = { board, view: { now: { ...FIRST_VIEW, items: ['agents', 'branch', 'ports', 'time', 'plugins'] } } };
  assert.match(await drawPart('/src/features/sidebar/TaskRow.svelte', { row: { task, parent: null, depth: 0, children: 1, folded: true, hidden: [] }, placed: true, live, acts }, everything), /⟦port-open⟧.*⟦time-now⟧.*⟦tab-blocked⟧.*⟦agents-idle⟧.*⟦task-children⟧/s);
  for (const act of ['archive', 'restore', 'snooze', 'pin', 'unpin', 'state', 'parent', 'move']) {
    assert.match(await drawPart('/src/features/sidebar/UndoBar.svelte', { programsOf: () => ['1'] }, { tidy: { last: { act, tasks: board.tasks } } }), new RegExp(`⟦undo-${act}⟧${['archive', 'snooze'].includes(act) ? '.*⟦undo-running⟧' : ''}.*⟦undo-submit⟧`, 's'));
  }
  assert.match(await drawPart('/src/features/sidebar/RemoveTaskDialog.svelte', { tasks: board.tasks }), /⟦task-remove-detail⟧.*⟦task-remove-submit⟧/s);
  assert.match(await drawPart('/src/features/sidebar/RemoveTaskDialog.svelte', { tasks: [{ ...board.tasks[0], folder: '/3' }] }), /⟦task-remove-worktree-detail⟧.*⟦task-remove-worktree⟧/s);
  assert.match(await draw({ board, task: 2, error: { key: 'error-task-unknown' } }), /⟦sidebar-search⟧.*⟦project-add⟧.*⟦project-add-folder⟧.*⟦menu-project-clone⟧.*⟦task-new⟧.*⟦project-fold⟧.*⟦project-remove⟧.*⟦task-archive-named⟧.*⟦panel-files⟧.*⟦file-tree⟧.*⟦file-mark-added⟧.*⟦file-mark-letter-changed⟧.*⟦file-mark-conflicted⟧.*⟦file-tree-more⟧.*⟦error-task-unknown⟧/s);
  assert.match(await drawPart('/src/features/sidebar/RemoveProjectDialog.svelte', { project: board.projects[0] }), /⟦project-remove-detail⟧.*⟦project-remove-submit⟧/s);
  assert.match(await drawPart('/src/features/palette/Palette.svelte', { sources: [], otherwise: () => [] }), /⟦palette-search⟧.*⟦palette-none⟧/s);
  const picking = { label: mark('palette-search'), value: '', none: '', inside: { title: '1', back: mark('palette-back') }, groups: [{ title: mark('palette-tasks'), rows: [{ id: '1', label: '1', detail: '2', icon: { project: '3', image: null }, keys: '⌘T', deeper: true }] }] };
  assert.match(await drawPart('/src/components/PickDialog.svelte', picking), /⟦palette-back⟧.*⟦palette-tasks⟧/s);
  const pages = /⟦settings-title⟧.*⟦settings-page-general⟧.*⟦settings-page-appearance⟧.*⟦settings-page-terminal⟧.*⟦settings-page-plugins⟧.*⟦settings-scope-all⟧.*⟦dialog-close⟧.*⟦error-settings⟧.*/s.source;
  const settingsPage = (page?: string) => drawPart('/src/features/settings/SettingsDialog.svelte', { at: page && { page } });
  assert.match(await settingsPage(), new RegExp(`${pages}⟦settings-language⟧.*⟦settings-reset⟧.*⟦settings-confirm-close⟧.*⟦settings-quit-twice⟧.*⟦settings-file⟧.*⟦settings-update-check⟧.*⟦settings-update-auto⟧`, 's'));
  const updating = (updates: object) => drawPart('/src/features/settings/UpdateSection.svelte', {}, undefined, updates);
  assert.match(await updating({ possible: false }), /⟦settings-update-unavailable⟧.*disabled.*⟦settings-update-check⟧.*disabled/s);
  assert.match(await updating({ checking: true }), /⟦update-checking⟧/);
  assert.match(await updating({ result: { key: 'error-update-network' } }), /⟦error-update-network⟧.*⟦settings-update-check⟧/s);
  assert.match(await updating({ found: '1' }), /⟦update-found⟧.*⟦update-open⟧/s);
  assert.match(await drawPart('/src/features/update/UpdateDialog.svelte', { version: '1' }), /⟦update-title⟧.*⟦update-detail⟧.*⟦update-submit⟧/s);
  assert.match(await drawPart('/src/features/update/UpdateDialog.svelte', { version: '1' }, undefined, { checking: true }), /disabled.*⟦update-checking⟧/s);
  assert.match(await drawPart('/src/features/notices/Notices.svelte', {}, undefined, { found: '1' }), /⟦update-found⟧.*⟦update-open⟧.*⟦dialog-close⟧/s);
  assert.match(await settingsPage('appearance'), new RegExp(`${pages}⟦settings-theme⟧.*⟦settings-theme-for-light⟧.*⟦settings-theme-for-dark⟧.*⟦settings-section-themes⟧.*⟦settings-theme-edit⟧.*⟦settings-theme-create⟧.*⟦settings-zoom⟧.*⟦settings-animation⟧.*⟦settings-dim⟧`, 's'));
  assert.match(await drawPart('/src/features/settings/ThemeEditor.svelte', { id: '1' }), /⟦settings-theme-back⟧.*⟦settings-theme-name⟧.*⟦settings-color-panel⟧.*⟦settings-color-bright-white⟧.*⟦settings-theme-remove-submit⟧/s);
  assert.match(await settingsPage('terminal'), new RegExp(`${pages}⟦settings-shell⟧.*⟦settings-font⟧.*⟦settings-font-size⟧.*⟦settings-shift-enter⟧.*⟦settings-program-copy⟧`, 's'));
  assert.doesNotMatch(await settingsPage('terminal'), /⟦settings-reset⟧/, '並びの値も、変えていなければ、戻すボタンは出ない');
  assert.match(await settingsPage('editor'), new RegExp(`${pages}⟦settings-autosave⟧.*⟦settings-autosave-delay⟧.*⟦settings-final-newline⟧.*⟦settings-editor-font-detail⟧.*⟦settings-wrap⟧.*⟦settings-vim⟧.*⟦settings-whitespace⟧.*⟦file-show-ignored⟧`, 's'));
  assert.match(await settingsPage('notifications'), new RegExp(`${pages}⟦tab-blocked⟧.*⟦settings-notice-active⟧.*⟦settings-notice-inactive⟧.*⟦settings-notice-badge⟧.*⟦settings-notice-allow-open⟧`, 's'));
  assert.match(await settingsPage('browser'), new RegExp(`${pages}⟦settings-browser-search⟧.*⟦settings-browser-search-url⟧.*⟦settings-browser-links⟧.*⟦settings-browser-profile⟧.*⟦settings-browser-profile-remove⟧.*⟦settings-browser-automation⟧`, 's'));
  for (const [page, item] of Object.entries({ shortcuts: 'settings-shortcuts-note', plugins: 'settings-plugin-add' })) {
    assert.match(await settingsPage(page), new RegExp(`${pages}⟦${item}⟧`, 's'));
  }
  assert.match(await settingsPage('quick'), new RegExp(`${pages}⟦settings-quick-menu⟧.*⟦settings-quick-edit⟧.*⟦settings-quick-copy⟧.*⟦settings-quick-remove⟧.*⟦settings-quick-add⟧.*⟦settings-quick-add-open⟧`, 's'));
  const quick = { name: '1', run: '1', to: '1.2' };
  assert.match(await drawPart('/src/features/quick/AllowDialog.svelte', { quick }), /⟦quick-allow-title⟧.*⟦quick-allow-detail⟧.*⟦quick-to-prompt⟧.*⟦quick-allow-more⟧.*⟦quick-allow-submit⟧/s);
  const quickDialog = (quick: object, names: string[] = []) => drawPart('/src/features/settings/QuickDialog.svelte', { quick, names, project: null });
  assert.match(await quickDialog(quick), /⟦quick-edit-title⟧.*⟦quick-name⟧.*⟦quick-to⟧.*⟦quick-to-tab⟧.*⟦quick-to-insert⟧.*⟦quick-prompt⟧.*⟦quick-save⟧/s);
  assert.match(await quickDialog({ name: '', run: '', to: '' }, ['']), /⟦quick-add-title⟧.*⟦quick-run⟧.*⟦quick-save⟧/s);
  const projectPage = (icon: string | null) => drawPart('/src/features/settings/SettingsDialog.svelte', { at: { page: 'project', project: 1 } }, { board: { ...board, projects: [{ ...board.projects[0], icon }] } });
  assert.match(await projectPage(null), /⟦settings-page-project⟧.*⟦settings-project-note⟧.*⟦settings-project-name⟧.*⟦settings-project-icon⟧.*⟦settings-project-icon-none⟧.*⟦settings-project-icon-choose⟧.*⟦settings-format⟧.*⟦settings-format-hint⟧.*⟦settings-format-note⟧/s);
  assert.match(await projectPage('/3'), /⟦settings-project-icon-remove⟧.*⟦settings-project-icon-choose⟧/s);
  const shortcut = (more: object) => drawPart('/src/features/settings/ShortcutRow.svelte', { title: '1', keys: '1', changed: true, waiting: false, error: null, ...more });
  assert.match(await shortcut({}), /⟦settings-shortcut-clear⟧.*⟦settings-shortcut-reset⟧/s);
  assert.match(await shortcut({ keys: null }), /⟦settings-shortcut-none⟧/);
  assert.match(await shortcut({ waiting: true }), /⟦settings-shortcut-press⟧/);
  // 画面にある項目が、探す表に全部ある。プラグインの行（数字の名前）は、表ではなく、プラグインから作る
  const { ITEMS } = await vite.ssrLoadModule('/src/features/settings/items.ts');
  const worktrees = await drawPart('/src/features/settings/SettingsDialog.svelte', { at: { page: 'worktree', project: 1 } }, { board });
  assert.match(worktrees, /⟦settings-worktree-create⟧.*⟦settings-inherit-value⟧.*⟦settings-worktree-base⟧.*⟦settings-inherit-value⟧.*⟦settings-worktree-place⟧.*⟦project-place-choose⟧.*⟦settings-worktree-prefix⟧/s);
  // 戻すボタンが戻すのは全体の値なので、プロジェクトだけの値の行には出さない
  assert.doesNotMatch(worktrees, /⟦settings-reset⟧/);
  assert.match(await settingsPage('worktree'), /⟦settings-worktree-prefix⟧.*⟦settings-reset⟧/s);
  assert.match(await drawPart('/src/features/settings/SettingsDialog.svelte', { at: { page: 'environment', project: 1 } }, { board }), /⟦settings-env-add⟧.*⟦settings-env-detail⟧.*⟦settings-env-name⟧.*⟦settings-env-paste⟧.*⟦settings-env-take⟧/s);
  for (const page of ['general', 'appearance', 'terminal', 'changes', 'browser', 'chat', 'notifications', 'worktree', 'quick', 'plugins', 'project']) {
    const html = await (page === 'project' ? projectPage(null) : settingsPage(page));
    const drawn = [...html.matchAll(/data-item="⟦([^⟧]*)⟧"/g)].map(([, key]) => key);
    const listed = ITEMS.filter(([of]: string[]) => of === page).map(([, label]: string[]) => label);
    assert.deepEqual([drawn.filter((key) => !listed.includes(key)), listed.filter((key: string) => !drawn.includes(key))], [[], []], `設定の「${page}」の項目が、ui/src/features/settings/items.ts の表と違う（左: 表に無い。1 行足す / 右: 画面に無い。消す）`);
  }
  const pane = (id: number) => ({ pane: { id, kind: 'x', number: 1 } });
  const front = { id: 5, root: { split: { id: 6, direction: 'right', ratio: 0.5, children: [pane(3), pane(4)] } }, focused: 3 };
  const kindOf = () => ({ view: () => {}, icon: 'terminal', title: () => mark('tab-title') });
  const tabs = { layout: { groups: [front], active: 5 }, front, zoomed: null, label: () => ({ number: 1, command: null }), badge: () => '8', status: () => 'done', message: () => null };
  assert.match(
    await drawPart('/src/features/tabs/TabStrip.svelte', { kindOf, tabs }),
    /⟦tab-done⟧.*⟦tab-title⟧.*⟦tab-close⟧.*⟦tab-menu⟧.*⟦tab-split⟧.*⟦side-right⟧.*⟦side-left⟧.*⟦side-down⟧.*⟦side-up⟧.*⟦pane-place⟧.*⟦side-up⟧.*⟦pane-detach⟧.*⟦pane-close⟧.*⟦pane-close-others⟧.*⟦group-close⟧.*⟦tab-new⟧.*⟦chat-new⟧.*⟦quick-title⟧.*⟦menu-quick-edit⟧/s,
  );
  const view = { task: 2, pane: pane(3).pane, at: { x: 0, y: 0, width: 1, height: 1 }, divided: true, shown: true, kindOf, focused: true };
  assert.match(await drawPart('/src/features/tabs/PaneView.svelte', { ...view, tabs }), /⟦tab-title⟧.*⟦pane-zoom⟧/s);
  assert.match(await drawPart('/src/features/tabs/PaneView.svelte', { ...view, tabs: { ...tabs, zoomed: 3 } }), /⟦pane-unzoom⟧/);
  assert.match(await drawPart('/src/features/tabs/TabList.svelte', { kindOf, tabs }), /⟦tab-list⟧.*⟦tab-title⟧.*⟦tab-close⟧/s);
  assert.match(await drawPart('/src/features/plugin-page/PluginPage.svelte', { kind: '1.2' }), /⟦page-missing⟧/);
  const browser = (page: object, more?: object) => drawPart('/src/features/browser/Browser.svelte', { data: { url: '', problem: null, zoom: 100, ...page } }, undefined, undefined, more);
  // ファイルに付けたメモ
  const taken = { id: 1, path: '1', old: false, from: 1, to: 1, quote: '', before: [], after: [], text: '1', sent: null };
  const noted = { of: () => ({ now: { notes: [taken, { ...taken, id: 2, sent: 1 }] }, port: {}, task: 1 }) };
  assert.match(await drawPart('/src/features/file/FileNotes.svelte', { task: 1, file: { path: '1', text: '' }, onNotes: () => {} }, {}, {}, { reviews: noted, changes: { of: () => ({ port: {} }) } }), /⟦note-menu⟧.*⟦note-send-new⟧.*⟦note-list⟧.*⟦note-sent⟧.*⟦note-remove-sent⟧/s);
  // 文字でないファイル
  const seen = (path: string, text: string | null = null) => ({ task: 1, url: '/1', focused: false, at: { path }, file: { path, text, changes: 0, kept: null, document: { text, locked: null } } });
  const seeing = (name: string, props: object) => drawPart(`/src/features/file/view/${name}.svelte`, props);
  assert.match(await drawPart('/src/features/file/ViewSwitch.svelte', { modes: ['rich', 'source', 'both', 'view'], mode: 'view' }), /⟦view-modes⟧.*⟦view-rich⟧.*⟦view-source⟧.*⟦view-both⟧.*⟦view-view⟧/s);
  assert.match(await drawPart('/src/features/file/markdown/MarkdownTools.svelte', { run: () => {} }), /⟦md-bold⟧.*⟦md-link⟧/s);
  assert.match(await seeing('ImageView', seen('1')), /⟦zoom-out⟧.*⟦zoom-in⟧.*⟦image-copy⟧/s);
  assert.match(await seeing('TableView', seen('1', '1,2\n3,4\n')), /⟦table-filter⟧.*⟦table-rows⟧.*⟦table-row-above⟧/s);
  assert.match(await seeing('NotebookView', seen('1', '')), /⟦notebook-failed⟧/);
  assert.match(await seeing('Unshown', { task: 1, path: '1', reason: mark('file-binary') }), /⟦file-binary⟧.*⟦file-open-outside⟧.*⟦file-reveal⟧/s);
  assert.match(await drawPart('/src/features/outline/OutlinePanel.svelte', { task: 1, focused: false }), /⟦outline-no(ne|-file)⟧/);
  assert.match(await browser({}), /⟦browser-back⟧.*⟦browser-forward⟧.*⟦browser-reload⟧.*⟦browser-address(-example)?⟧/s);
  assert.match(await browser({ url: 'http://1', loading: true }), /⟦browser-stop⟧/);
  assert.match(await browser({ url: 'http://1' }), /⟦page-pick⟧.*⟦page-shot⟧.*⟦page-find-open⟧.*⟦page-size-phone⟧.*⟦page-scheme-dark⟧.*⟦page-private⟧.*⟦history-forget-all⟧.*⟦page-record⟧.*⟦page-devtools⟧/s);
  assert.match(await browser({ url: 'http://1', look: { size: [390, 844] }, muted: true, profile: '1' }), /⟦page-profile⟧.*⟦page-unmute⟧.*⟦page-size-turn⟧/s);
  assert.match(await browser({ url: 'http://1', apart: true }), /⟦page-apart-now⟧.*⟦page-together⟧/s);
  assert.match(await browser({ url: 'http://1', problem: { key: 'browser-problem-certificate' } }), /⟦page-trust⟧/);
  assert.match(await browser({ url: 'http://1', notes: [{ id: 1, text: '1', kind: 'ask', selector: '1', label: '1' }] }), /⟦page-give-title⟧.*⟦page-note-ask⟧.*⟦page-note-remove⟧.*⟦page-give-copy⟧.*⟦page-give⟧.*⟦note-send-new⟧.*⟦note-send-chat⟧/s);
  const asks = (question: string, more: object = {}) => browser({ url: 'http://1', asking: { question, site: '1', origin: '1', text: '2', usual: '', ...more } });
  assert.match(await asks('confirm'), /⟦browser-asking⟧.*⟦dialog-cancel⟧.*⟦browser-asking-ok⟧/s);
  assert.match(await asks('login'), /⟦page-asks-login⟧.*⟦page-login-user⟧.*⟦page-login-password⟧/s);
  for (const question of ['app', 'camera', 'microphone', 'both']) assert.match(await asks(question), new RegExp(`⟦page-asks-${question}⟧.*⟦page-asks-always⟧.*⟦page-asks-refuse⟧.*⟦page-asks-allow⟧`, 's'));
  const part = (name: string, props: object, more?: object) => drawPart(`/src/features/browser/${name}.svelte`, props, undefined, undefined, more);
  const spot = { ref: 'e1', label: '1', box: { x: 0, y: 0, width: 1, height: 1 } };
  assert.match(await part('NoteCard', { spot }), /⟦page-note-text⟧.*⟦page-note-change⟧.*⟦page-note-add⟧/s);
  assert.match(await part('Picker', { notes: [], tab: '1.1', scale: 1 }), /⟦page-pick⟧.*⟦page-pick-hint⟧/s);
  assert.match(await part('Sketch', { url: '1' }), /⟦page-sketch-pen⟧.*⟦page-sketch-eraser⟧.*⟦menu-undo⟧.*⟦page-sketch-done⟧/s);
  assert.match(await part('Find', { tab: '1.1' }), /⟦page-find⟧.*⟦page-find-previous⟧.*⟦page-find-next⟧/s);
  assert.match(await part('SizeDialog', { look: { size: null } }), /⟦page-size-width⟧.*⟦page-size-mobile⟧.*⟦page-size-submit⟧/s);
  assert.match(await part('History', {}), /⟦history-search⟧.*⟦history-none⟧/s);
  const savings = ['going', 'done', 'failed', 'stopped'].map((now, id) => ({ id, file: '/1', percent: null, now }));
  assert.match(await part('Downloads', {}, { pages: { savings } }), /⟦download-count⟧.*⟦download-stopped⟧.*⟦download-failed⟧.*⟦download-done⟧.*⟦file-reveal⟧.*⟦download-going⟧.*⟦download-stop⟧/s);
  assert.match(await browser({ url: 'http://1', problem: { key: 'browser-problem-refused' } }), /⟦browser-problem-refused⟧.*⟦browser-reload⟧/s);
  // ソース管理
  const changed = (area: string, more: object = {}) => ({ area, path: '1/2', old: null, kind: 'changed', added: 1, deleted: 2, submodule: false, sides: null, ...more });
  const files = [changed('conflicted'), changed('staged', { old: '3', kind: 'renamed' }), changed('staged', { path: '4', old: '3', kind: 'copied' }), changed('unstaged', { kind: 'deleted' }), changed('unstaged', { path: '4', kind: 'retyped' }), changed('untracked', { kind: 'added' })];
  const now = { top: '/1', prefix: '', branch: '1', head: '1', upstream: { name: '2', tip: '3', ahead: 1, behind: 1, rewritten: true }, base: { name: '4', ahead: 1, behind: 1 }, doing: null, files, more: 2, staged: '', remote: true, next: 'commit' };
  const state = { task: 1, now, inside: { all: [], chosen: '' }, committed: [changed('committed')], error: null, failure: null, discarded: null, busy: null, message: '', amending: false, closed: new Set(), selected: new Set(), current: null, tried: 'commit', written: '', follow: () => () => {}, port: { branches: async () => [] } };
  const note = { id: 1, path: '1/2', old: false, from: 1, to: 2, quote: '3', text: '4', sent: 1 };
  const review = { now: { base: '1', branch: '0', draft: '', viewed: ['5'], notes: [note, { ...note, id: 2, sent: null }] }, ready: Promise.resolve(), keep: () => {} };
  const reviews = { of: () => review };
  const panel = (more: object) => drawPart('/src/features/changes/ChangesPanel.svelte', { task: 1 }, {}, {}, { reviews, changes: { of: () => ({ ...state, ...more }) } });
  assert.match(
    await panel({ failure: { key: 'error-change-failed' }, discarded: { id: '1', count: 1 } }),
    /⟦change-branch⟧.*⟦change-filter⟧.*⟦change-menu⟧.*⟦change-fetch⟧.*⟦change-replace⟧.*⟦change-update⟧.*⟦change-base-choose⟧.*⟦change-amend⟧.*⟦change-as-tree⟧.*⟦change-discard-all⟧.*⟦change-moved⟧.*⟦change-move-back⟧.*⟦change-move-keep⟧.*⟦change-base⟧.*⟦change-update-short⟧.*⟦change-rewritten⟧.*⟦change-message⟧.*⟦change-commit⟧.*⟦error-change-failed⟧.*⟦change-discarded⟧.*⟦change-restore⟧/s,
  );
  const rows = await panel({});
  assert.match(rows, /⟦change-area-conflicted⟧.*⟦change-resolve-one⟧.*⟦change-area-staged⟧.*⟦change-unstage-all⟧.*⟦change-kind-renamed⟧.*⟦change-unstage-one⟧.*⟦change-kind-copied⟧.*⟦change-area-unstaged⟧.*⟦change-stage-all⟧.*⟦change-kind-retyped⟧.*⟦change-discard-one⟧.*⟦change-stage-one⟧.*⟦change-area-untracked⟧.*⟦file-tree-more⟧/s);
  assert.match(await panel({ now: null }), /⟦change-unmanaged⟧.*⟦change-start⟧/s);
  assert.match(await panel({ inside: { all: ['1', '2'], chosen: '1' } }), /⟦change-repository⟧.*⟦change-branch⟧/s);
  assert.match(await panel({ error: { key: 'error-change-failed' } }), /⟦error-change-failed⟧/);
  assert.match(await panel({ now: { ...now, files: [], more: 0 }, committed: [] }), /⟦change-none⟧/);
  assert.match(await panel({ now: { ...now, files: [], more: 0 } }), /⟦change-area-committed⟧.*⟦change-kind-changed⟧/s);
  assert.match(await panel({ now: { ...now, upstream: null, branch: null, next: 'publish' } }), /⟦change-branch-none⟧.*⟦change-publish⟧/s);
  assert.match(await panel({ now: { ...now, doing: { operation: 'rebase', branch: '1', step: [1, 2] } } }), /⟦change-doing-rebase⟧.*⟦change-doing-step⟧.*⟦change-doing-conflicts⟧.*⟦change-abort⟧.*⟦change-skip⟧.*⟦change-continue⟧.*⟦change-resolve-ask⟧/s);
  assert.match(await panel({ amending: true }), /⟦change-amend-detail⟧.*⟦change-amend-stop⟧.*⟦change-amend-submit⟧/s);
  for (const [busy, word] of Object.entries({ write: 'writing', name: 'naming', commit: 'committing', push: 'pushing', pull: 'pulling', sync: 'syncing', fetch: 'fetching', update: 'updating', step: 'stepping' })) assert.match(await panel({ busy }), new RegExp(`⟦change-${word}⟧.*⟦change-stop⟧`, 's'));
  const dialog = (name: string, props: object) => drawPart(`/src/features/changes/${name}.svelte`, { changes: state, now, ...props }, {}, {}, { reviews });
  // メッセージを書いてもらうボタンと、コミットの続き。起点のブランチに直接プッシュするときは、確かめる
  assert.match(await panel({}), /⟦change-message-hint⟧.*⟦change-write⟧.*⟦change-commit⟧.*⟦change-ship-more⟧.*⟦change-ship-write⟧.*⟦change-ship-then⟧/s);
  assert.match(await panel({ message: '1' }), /^(?!.*⟦change-write⟧).*⟦change-ship⟧/s);
  assert.match(await dialog('ShipDialog', { branch: '1' }), /⟦change-ship-title⟧.*⟦change-ship-to⟧.*⟦change-ship-move⟧.*⟦task-branch⟧.*⟦task-branch-example⟧.*⟦change-ship⟧/s);
  assert.match(await panel({ failure: { key: 'error-change-failed' } }), /⟦error-close⟧.*⟦change-fix⟧.*⟦note-send-new⟧/s);
  assert.match(await dialog('BranchDialog', {}), /⟦change-branch-title⟧.*⟦change-branch-search⟧.*⟦change-branch-carry⟧.*⟦change-branch-create⟧/s);
  assert.match(await dialog('BranchDialog', { base: true }), /⟦change-base-title⟧.*⟦change-base-search⟧.*⟦change-base-all⟧.*⟦change-base-auto⟧.*⟦change-base-submit⟧/s);
  assert.match(await dialog('DiscardDialog', { files }), /⟦change-discard-title⟧.*⟦change-discard-fresh⟧.*⟦change-discard-detail⟧.*⟦change-discard-submit⟧/s);
  assert.match(await dialog('ReplaceDialog', { upstream: now.upstream }), /⟦change-replace-title⟧.*⟦change-replace-detail⟧.*⟦change-replace-submit⟧/s);
  assert.match(await dialog('UpdateDialog', { now: { ...now, files: [] } }), /⟦change-update-title⟧.*⟦change-update-how⟧.*⟦change-update-rebase⟧.*⟦change-update-rebase-detail⟧.*⟦change-update-pushed⟧.*⟦change-update-submit⟧/s);
  // 差分
  const { DiffStore } = await vite.ssrLoadModule('/src/app/diffs.svelte.ts');
  const stores = { reviews, changes: { of: () => state }, diffs: new DiffStore({}, () => true) };
  for (const kind of ['uncommitted', 'staged', 'unstaged', 'branch', 'committed', 'commit']) {
    const named = kind === 'branch' ? 'diff-scope-(?:branch|base)' : `diff-scope-${kind}`;
    assert.match(await drawPart('/src/features/changes/diff/DiffPane.svelte', { task: 1, data: { scope: { kind, id: '1' } } }, {}, {}, stores), new RegExp(`⟦diff-scope⟧.*⟦${named}⟧.*⟦diff-previous⟧.*⟦diff-next⟧.*⟦diff-split⟧.*⟦diff-menu⟧.*⟦diff-wrap⟧.*⟦diff-spaces⟧.*⟦diff-tests⟧.*⟦diff-beside⟧.*⟦diff-fold-all⟧`, 's'));
  }
  assert.match(await drawPart('/src/features/changes/diff/DiffFind.svelte', { text: '1', found: { count: 2, index: 1 } }), /⟦diff-find⟧.*⟦find-count⟧.*⟦diff-find-previous⟧.*⟦diff-find-next⟧.*⟦dialog-close⟧/s);
  assert.match(await drawPart('/src/features/changes/diff/DiffTree.svelte', { files: files.slice(1, 3).map((file) => ({ file, viewed: true })), current: '4' }), /⟦change-list⟧.*⟦change-kind-renamed⟧.*⟦diff-viewed⟧/s);
  // 履歴。日時の書き方に、画面の言語を使う
  Object.assign(globalThis, { document: { documentElement: { lang: 'ja' } } });
  const logged = { id: '1234567', parents: [], author: '1', time: 1, subject: '1', refs: ['branch', 'remote', 'tag', 'tag'].map((kind, i) => ({ kind, name: `${i}` })) };
  const past = (now: object | null) => ({ task: 1, round: 0, follow: () => () => {}, port: {}, history: { now, error: null, chosen: '1234567', more: () => {}, load: async () => {} } });
  const historyPane = (now: object | null) => drawPart('/src/features/changes/history/HistoryPane.svelte', { task: 1, data: { all: true } }, {}, {}, { reviews, changes: { of: () => past(now) } });
  assert.match(await historyPane({ head: '1234567', branch: '9', commits: [logged], more: true }), /⟦history-scope⟧: ⟦history-all⟧.*⟦history-own⟧.*⟦history-list⟧.*⟦history-more⟧.*⟦change-open⟧.*⟦history-switch⟧.*⟦history-branch⟧.*⟦history-detach⟧.*⟦history-pick⟧.*⟦history-undo⟧.*⟦history-explain⟧.*⟦history-copy-id⟧.*⟦history-copy-message⟧.*⟦history-details⟧.*⟦dialog-close⟧/s);
  assert.match(await historyPane({ head: null, branch: '1', commits: [], more: false }), /⟦history-no-commits⟧/);
  for (const [act, ...keys] of [
    [{ do: 'branch' }, 'history-branch-title', 'history-branch-name', 'change-branch-carry', 'change-branch-create'],
    [{ do: 'switch', branch: '1', remote: false }, 'history-switch-title', 'change-branch-switch'],
    [{ do: 'detach' }, 'history-detach-title', 'history-detach-detail', 'history-detach-submit'],
    [{ do: 'pick', undo: false }, 'history-pick-title', 'history-pick-detail', 'history-pick-submit'],
    [{ do: 'pick', undo: true }, 'history-undo-title', 'history-undo-detail', 'history-undo-submit'],
  ] as [object, ...string[]][]) assert.match(await dialog('history/CommitDialog', { commit: logged, act, branch: '1' }), new RegExp(keys.map((key) => `⟦${key}⟧`).join('.*'), 's'));
  const hunk = { old: 50, new: 50, title: '', lines: [' 1', ' 2', ' 3', '+4', '\\ No newline'] };
  const section = (diff: object) => drawPart('/src/features/changes/diff/FileSection.svelte', { view: { live: true, task: 1 }, review, diff: { file: { ...files[1], old: null }, opened: [], places: { 1: null }, writing: null, words: '', ...diff }, height: 1 }, {}, {}, stores);
  const read = { hunks: [hunk], binary: false, cut: true, modes: ['1', '2'] };
  assert.match(await section({ patch: read }), /⟦diff-fold⟧.*⟦change-kind-renamed⟧.*⟦diff-view⟧.*⟦diff-modes⟧.*⟦note-lost⟧.*⟦note-sent⟧.*⟦note-edit⟧.*⟦note-remove⟧.*⟦note-on⟧.*⟦diff-cut⟧/s);
  assert.match(await section({ patch: { ...read, version: '5' } }), /⟦diff-viewed⟧/);
  assert.match(await section({ file: { ...files[0], old: null }, patch: read, conflicts: [] }), /⟦change-resolve⟧/);
  assert.match(await section({ file: { ...files[0], old: null }, patch: read, conflicts: [{ line: 1, base: null, mark: '1' }] }), /⟦conflict-left⟧/);
  const bar = (rebasing: boolean) => drawPart('/src/features/changes/diff/ConflictBar.svelte', { conflict: { line: 1, base: ['1'], mark: '1' }, rebasing });
  assert.match(await bar(false), /⟦conflict-at⟧.*⟦change-take-current⟧.*⟦change-take-incoming⟧.*⟦change-take-both⟧.*⟦conflict-base⟧/s);
  assert.match(await bar(true), /⟦change-take-onto⟧.*⟦change-take-own⟧/s);
  assert.match(await drawPart('/src/features/changes/diff/NoteEditor.svelte', { writing: { ...note, note: null }, text: '' }), /⟦note-on⟧.*⟦note-text⟧.*⟦note-hint⟧.*⟦dialog-cancel⟧.*⟦note-add⟧/s);
  assert.match(await drawPart('/src/features/changes/diff/NoteEditor.svelte', { writing: { ...note, note: 1 }, text: '' }), /⟦note-save⟧/);
  assert.match(await drawPart('/src/features/changes/diff/NotesMenu.svelte', { task: 1, review, places: {} }), /⟦note-menu⟧.*⟦note-send-new⟧.*⟦note-send-chat⟧.*⟦note-list⟧.*⟦note-sent⟧.*⟦note-remove-sent⟧/s);
  assert.match(await section({ patch: { ...read, hunks: [], modes: null } }), /⟦diff-same⟧/);
  assert.match(await section({ patch: { ...read, binary: true } }), /⟦diff-binary⟧/);
  assert.match(await section({ large: true }), /⟦diff-large⟧.*⟦diff-large-show⟧/s);
  assert.match(await section({ failed: true }), /⟦diff-failed⟧/);
  assert.match(await section({ folded: true }), /⟦diff-unfold⟧/);
  const lines = { type: 'line', line: { kind: 'add', old: null, new: 1, text: '1', open: true }, part: null };
  assert.match(await drawPart('/src/features/changes/diff/Rows.svelte', { rows: [lines, { type: 'gap', gap: { old: 9, new: 9, count: 30, title: '' } }, { type: 'gap', gap: { old: 9, new: 9, count: null, title: '' } }], from: 0, height: 1, current: 0 }), /⟦diff-no-newline⟧.*⟦diff-gap-below⟧.*⟦diff-gap-above⟧.*⟦diff-gap⟧.*⟦diff-gap-rest⟧/s);
  assert.match(await drawPart('/src/features/changes/diff/Rows.svelte', { rows: [{ type: 'gap', gap: { old: 9, new: 9, count: 30, title: '' } }], from: 0, height: 1, current: 0, sealed: true }), /⟦diff-gap-sealed⟧/);
  assert.match(await drawPart('/src/features/tabs/RunningDialog.svelte', {}), /⟦running-title⟧.*⟦dialog-close⟧/s);
  assert.match(await drawPart('/src/features/tabs/SaveDialog.svelte', { task: 1, files: ['1'] }), /⟦save-title⟧.*⟦save-detail⟧.*⟦save-discard⟧.*⟦dialog-cancel⟧.*⟦file-save⟧/s);
  assert.match(await drawPart('/src/features/tabs/SaveDialog.svelte', { task: 1, files: ['1', '2'] }), /⟦save-title-many⟧/);
  assert.match(await drawPart('/src/features/search/SearchPanel.svelte', { task: 1 }), /⟦search-contents⟧.*⟦find-regex⟧.*⟦search-narrow⟧.*⟦search-folder⟧.*⟦search-folder-clear⟧.*⟦search-include⟧.*⟦search-exclude⟧.*⟦search-ignored⟧.*⟦error-search-regex⟧.*⟦search-more⟧.*⟦search-results⟧.*⟦search-names⟧/s);
  search.error = null as never;
  assert.match(await drawPart('/src/features/search/SearchPanel.svelte', { task: 1 }), /⟦search-count⟧/);
  assert.match(await drawPart('/src/features/quick-open/QuickOpen.svelte', { task: 1 }), /⟦quick-open⟧.*⟦quick-open-hint⟧/s);
  for (const [naming, words] of [
    [{ folder: false, into: '' }, /⟦file-new-title⟧.*⟦file-name⟧.*⟦file-new-submit⟧/s],
    [{ folder: true, into: '1' }, /⟦folder-new-title⟧.*⟦file-name-in⟧.*⟦file-new-submit⟧/s],
    [{ row }, /⟦file-rename-title⟧.*⟦file-rename-submit⟧/s],
  ] as const) {
    assert.match(await drawPart('/src/features/files/NameDialog.svelte', { naming, operations: {} }), words);
  }
  assert.match(await drawPart('/src/features/file/FilePane.svelte', { task: 1, data: {} }), /⟦file-none⟧/);
  assert.match(await drawPart('/src/features/file/FilePane.svelte', { task: 1, data: { path: '1' } }), /⟦error-file-failed⟧.*⟦file-binary⟧.*⟦file-open-outside⟧.*⟦file-reveal⟧.*⟦file-bom⟧.*⟦file-crlf⟧/s);
  for (const [change, words] of [
    [{ conflict: 'changed' }, /⟦file-conflict-changed⟧.*⟦file-compare⟧.*⟦file-reload⟧.*⟦file-overwrite⟧.*⟦file-later⟧/s],
    [{ conflict: 'gone' }, /⟦file-conflict-gone⟧.*⟦file-recreate⟧/s],
    [{ against: '' }, /⟦file-comparing⟧.*⟦file-save⟧.*⟦file-compare-close⟧/s],
  ] as const) {
    assert.match(await drawPart('/src/features/file/FileNotice.svelte', { file: { ...file, ...change } }), words);
  }
  const cursor = { line: 1, column: 1, selected: 0 };
  for (const [locked, word] of Object.entries({ outside: 'file-locked-outside', denied: 'file-locked-denied', encoding: 'file-locked-encoding' })) {
    assert.match(await drawPart('/src/features/file/FileBar.svelte', { file: { ...file, document: { ...file.document, locked } }, cursor }), new RegExp(`⟦${word}⟧.*⟦file-cursor⟧`, 's'));
  }
  assert.match(await drawPart('/src/features/file/FileBar.svelte', { file, cursor: { ...cursor, selected: 2 } }), /⟦file-selected⟧/);
  assert.match(await drawPart('/src/features/file/FileBar.svelte', { file: { ...file, document: { ...file.document, text: '1' }, committed: '1' }, cursor }), /⟦change-none⟧.*⟦file-changes⟧/s);
  assert.match(await drawPart('/src/features/tabs/CloseTabDialog.svelte', { title: '1', count: 1 }), /⟦tab-close-title⟧.*⟦tab-close-detail⟧.*⟦tab-close-submit⟧/s);
  assert.match(await drawPart('/src/features/tabs/CloseTabDialog.svelte', { title: '1', count: 2 }), /⟦group-close-title⟧/);
  assert.match(await drawPart('/src/features/tabs/CloseTabDialog.svelte', { title: '1', count: 2, others: true }), /⟦pane-close-others-title⟧/);
  const draws = async (part: string, props: object, ...keys: string[]) => assert.match(await drawPart(`/src/features/chat/${part}.svelte`, props), new RegExp(keys.map((key) => `⟦${key}⟧`).join('.*'), 's'));
  const pick = { value: '1', name: '1', detail: '2' };
  const items = [
    { type: 'user', text: '1', attachments: [{ id: 1, name: '1', type: 'image', width: 1, height: 1, bytes: 1, path: null }] },
    { type: 'tool', title: '1', kind: 'execute', progress: 'failed', places: [] },
    { type: 'permission', tool: 2, options: ['allow_once', 'allow_always', 'reject_once', 'reject_always'].map((kind) => ({ id: kind, name: '1', kind })), answer: null },
    { type: 'question', message: '1', fields: [{ key: '1', title: '1', detail: '2', required: true, kind: 'many', picks: [pick], default: null }], answer: null },
    { type: 'plan', steps: [{ text: '1', progress: 'completed' }] },
    { type: 'agent', text: '```\n1\n```' },
    { type: 'note', note: 'unset', name: '1', value: '1' },
    { type: 'end', result: 'failed', seconds: 1, detail: '1', spot: {}, work: { from: '1', to: { tree: '2' }, files: 1, added: 2, deleted: 3 } },
    { type: 'thought', text: '' },
    { type: 'subagent', title: '', detail: '', model: '', progress: 'in_progress', stoppable: true, since: 1 },
  ];
  const written = { port: { image: async () => null, text: async () => null }, draft: { text: '', commands: [], adding: 0, touch: () => {} } };
  const talk = { agent: '1', title: '1', phase: 'working', since: 1, options: [{ id: '1', name: '', detail: '', category: 'mode', value: '1', picks: [pick] }], takes: null, attachments: [], queue: [], held: null, asks: [3, 4], asked: [], subagents: [], secrets: [], suggestion: '', shelf: [], problem: null, can: { steer: true, fork: true, compact: true }, origin: null, born: 'fork', undo: true, next: null, briefing: false, quota: null };
  const chat = { id: 1, view: talk, ...written, entries: items.map((item, i) => ({ number: i + 1, item, text: 'text' in item ? item.text : '', changes: 0 })), item: (number: number) => items[number - 1], edited: (_: number, text: string) => text, writing: true, alive: true, resting: false, isRunning: () => true, background: [] };
  await draws('Chat', { data: null }, 'chat-missing');
  await draws('Timeline', { chat }, 'chat-timeline', 'chat-work', 'chat-work-execute', 'chat-copy', 'chat-note-unset', 'chat-end-failed', 'chat-thought');
  await draws('Work', { chat, entries: chat.entries.slice(1, 5), live: true }, 'chat-tool-failed', 'chat-permission-waiting', 'chat-plan');
  await draws('Ask', { chat, number: 3 }, 'tab-blocked', 'chat-permission-title', 'chat-allow-once', 'chat-allow-always', 'chat-reject-once', 'chat-reject-always', 'chat-ask-more');
  await draws('Ask', { chat, number: 4 }, 'tab-blocked', 'chat-question-skip', 'chat-question-submit');
  const helper = { number: 10, item: items[9] };
  const helped = { ...talk, asks: [3], asked: [{ number: 3, within: 10, item: items[2] }], subagents: [helper] };
  await draws('SubagentList', { chat, view: helped }, 'chat-subagents', 'chat-subagent', 'chat-took', 'chat-subagent-stop');
  await draws('SubagentView', { chat: { ...chat, view: helped }, one: helper }, 'chat-subagent-back', 'chat-subagent', 'chat-took', 'chat-stop');
  await draws('SubagentView', { chat, one: { ...helper, item: { ...items[9], progress: 'completed' } } }, 'chat-subagent-back', 'chat-subagent-done');
  await draws('Ask', { chat: { ...chat, view: helped }, number: 3 }, 'tab-blocked', 'chat-subagent', 'chat-permission-title');
  await draws('Now', { chat, view: { ...talk, asks: [] } }, 'tab-working', 'chat-took', 'tab-done');
  await draws('Now', { chat, view: { ...talk, phase: 'starting', asks: [] } }, 'chat-starting');
  const attached = [...items[0].attachments!, { id: 2, name: '1', type: 'file', path: '1', folder: false }, { id: 3, name: '1', type: 'excerpt', source: 'diff', uri: '', brief: '1', lines: 1, bytes: 1, note: '1' }];
  await draws('ExcerptDialog', { chat, item: attached[2], editable: true }, 'chat-excerpt-note', 'chat-excerpt-note-example', 'dialog-close', 'chat-excerpt-save');
  await draws('Composer', { chat: { ...chat, draft: { ...chat.draft, adding: 1 } }, view: { ...talk, takes: { images: false }, attachments: attached }, agent: '1', agents: [] }, 'chat-attachments', 'chat-detach', 'chat-detach', 'chat-attaching', 'error-chat-no-images', 'chat-attach', 'chat-attach-files', 'chat-attach-secret');
  await draws('Composer', { chat, view: { ...talk, phase: 'ready', asks: [], suggestion: '⟦1⟧', shelf: ['1'] }, agent: '1', agents: [] }, '1', 'chat-attach', 'chat-shelf', 'chat-suggestion', 'chat-more');
  await draws('ManyDialog', { chat, agents: [{ id: '1', name: '1' }] }, 'chat-many-title', 'chat-many-detail', 'dialog-cancel', 'chat-many-submit');
  await draws('SecretDialog', { chat }, 'chat-secret-title', 'chat-secret-detail', 'chat-secret-name', 'chat-secret-value', 'chat-secret-submit');
  await draws('SecretCard', { chat, ask: { id: 1, name: '1', detail: '2' } }, 'chat-secret-ask', 'chat-secret-detail', 'chat-secret-refuse', 'chat-secret-give');
  await draws('Composer', { chat, view: { ...talk, asks: [4] }, agent: '1', agents: [{ id: '1', name: '1', icon: null }, { id: '2', name: '2', icon: null }] }, 'chat-input', 'chat-input-example', 'chat-agent', 'chat-mode', 'chat-stop');
  // 許可の確認を待っている間は、断る代わりの指示になる
  await draws('Composer', { chat, view: talk, agent: '1', agents: [] }, 'chat-instead-example', 'chat-more', 'chat-remove', 'chat-send-instead');
  await draws('Composer', { chat, view: { ...talk, asks: [] }, agent: '1', agents: [] }, 'chat-send-now');
  await draws('ChatMenu', { chat, view: talk, working: false }, 'chat-more', 'chat-again', 'chat-again-detail', 'chat-side', 'chat-compact', 'chat-restart', 'chat-clear', 'chat-remove');
  const waiting = { ...talk, asks: [], queue: [{ id: 1, text: '1', attachments: [] }] };
  await draws('Queue', { chat, view: waiting }, 'chat-queue', 'chat-queue-move', 'chat-queue-now', 'chat-queue-edit', 'chat-queue-remove');
  await draws('Queue', { chat, view: { ...waiting, phase: 'ready' } }, 'chat-queue-resume');
  await draws('Queue', { chat, view: { ...waiting, queue: [{ id: 1, text: '1', attachments: [] }, { id: 2, text: '2', attachments: [] }] } }, 'chat-queue-merge');
  await draws('QueueRow', { text: '1', attached: '', editing: true, now: true }, 'chat-queue-text', 'chat-queue-cancel', 'chat-queue-save');
  await draws('OriginBar', { chat, view: talk, origin: 1 }, 'chat-origin', 'chat-origin-bring', 'chat-origin-open');
  await draws('OriginBar', { chat, view: { ...talk, born: 'handed' }, origin: 1 }, 'chat-origin-handed', 'chat-origin-open');
  await draws('OriginBar', { chat, view: { ...talk, born: 'handed', briefing: true }, origin: 1 }, 'chat-origin-briefing');
  await draws('OriginBar', { chat, view: { ...talk, born: 'side' }, origin: 1 }, 'chat-origin-side');
  await draws('NextAgent', { chat, view: talk, agent: '1' }, 'chat-next', 'chat-next-cancel');
  await draws('QuotaCard', { chat, quota: { resets: null, retry: null } }, 'chat-quota', 'chat-quota-wait');
  await draws('End', { chat, number: 1, item: { type: 'end', result: 'quota', seconds: 1, detail: '' }, last: true }, 'chat-end-quota');
  await draws('BackgroundList', { entries: chat.entries.slice(1, 2) }, 'chat-background');
  await draws('Notice', { item: { type: 'note', note: 'switched', name: '1', value: '' } }, 'chat-note-switched');
  await draws('ChatMenu', { chat, view: { ...talk, agent: '2' }, working: false }, 'chat-switch', 'chat-hand', 'chat-remove');
  const ended = { ...chat, resting: true, view: { ...talk, phase: 'ready' } };
  await draws('End', { chat: ended, number: 8, item: items[7], last: true }, 'chat-end-failed', 'chat-changed', 'chat-continue', 'chat-fork');
  await draws('UserRow', { chat, text: '1', attachments: [], onRewind: () => {} }, 'chat-rewind');
  await draws('Rewound', { turns: 2, onUndo: () => {} }, 'chat-rewound', 'chat-undo');
  await draws('RewindDialog', { chat, number: 1 }, 'chat-rewind-title', 'chat-rewind-detail', 'dialog-cancel', 'chat-rewind-submit');
  await draws('RewindDialog', { chat, number: null }, 'chat-undo-title', 'chat-undo');
  await draws('Notice', { item: { type: 'note', note: 'unrecorded', name: '', value: '' } }, 'chat-note-unrecorded');
  const compaction = { progress: 'completed', summary: '1', error: '', before: 120_000, after: 20_000 };
  await draws('CompactionRow', { compaction }, 'chat-compacted-size');
  for (const [progress, key] of [['in_progress', 'chat-compacting'], ['failed', 'chat-compact-failed'], ['cancelled', 'chat-compact-cancelled'], ['completed', 'chat-compacted']]) await draws('CompactionRow', { compaction: { ...compaction, progress, before: null } }, key!);
  await draws('Notice', { item: { type: 'note', note: 'cleared', name: '', value: '' } }, 'chat-note-cleared');
  await draws('ToEnd', { fresh: false }, 'chat-to-end');
  await draws('ToEnd', { fresh: true }, 'chat-to-end-new');
  await draws('Find', { chat }, 'chat-find', 'find-older', 'find-newer', 'dialog-close');
  await draws('Picture', { src: '1', name: '' }, 'picture-label');
  await draws('ContextButton', { chat, usage: { used: 1000, size: 2000, cost: { amount: 1, currency: 'USD' } }, compactable: true }, 'chat-context', 'chat-context-used', 'chat-context-cost', 'chat-compact');
  await draws('TimelineMenu', { chat, children: () => {} }, 'chat-said-menu');
  assert.match(await drawPart('/src/components/PictureDialog.svelte', { t: mark, all: [{ src: '1', name: '', path: '' }, { src: '2', name: '', path: '' }] }), /⟦picture-label⟧.*⟦picture-place⟧.*⟦find-previous⟧.*⟦find-next⟧.*⟦dialog-close⟧.*⟦image-copy⟧/s);
  await draws('Composer', { chat, view: { ...talk, asks: [], can: { ...talk.can, steer: false } }, agent: '1', agents: [] }, 'chat-send-later');
  for (const note of ['no_images', 'lost']) await draws('Notice', { item: { type: 'note', note, name: '', value: '' } }, `chat-note-${note.replace('_', '-')}`);
  await draws('Welcome', { task: 2, name: '1', current: 1 }, 'chat-welcome');
  for (const [kind, ...keys] of [['setup', 'chat-setup-title', 'chat-setup-submit'], ['auth', 'chat-auth-title', 'chat-auth-detail', 'chat-retry'], ['version', 'chat-version-title', 'chat-retry'], ['failed', 'chat-problem-title', 'chat-retry']]) await draws('ProblemCard', { chat, name: '1', problem: { kind, detail: '1' } }, ...keys);
  assert.match(await drawPart('/src/components/FindBar.svelte', { t: mark, label: mark('find-label'), found: { count: 0, index: 0 }, options: true }), /⟦find-label⟧.*⟦find-case⟧.*⟦find-regex⟧.*⟦find-older⟧.*⟦find-newer⟧.*⟦dialog-close⟧/s);
  assert.match(
    await drawPart('/src/features/terminal/Terminal.svelte', { task: 2, pane: 3, divided: true }),
    /⟦terminal-menu⟧.*⟦menu-paste⟧.*⟦menu-select-all⟧.*⟦menu-find⟧.*⟦menu-split-right⟧.*⟦menu-pane-zoom⟧.*⟦menu-pane-equalize⟧.*⟦menu-screen-clear⟧.*⟦menu-terminal-reset⟧.*⟦terminal-reset-detail⟧.*⟦terminal-copy-name⟧/s,
  );
  assert.match(await drawPart('/src/features/terminal/Stopped.svelte', { reason: { key: 'terminal-lost' } }), /⟦terminal-lost⟧.*⟦terminal-reopen⟧/s);
  assert.match(await drawPart('/src/features/terminal/Stopped.svelte', { reason: { key: 'error-terminal-version', args: { count: 2 } } }), /⟦error-terminal-version⟧.*⟦terminal-replace⟧/s);
});

test('印の無い文字と属性を見つける', () => {
  assert.deepEqual(untranslated('<!--x--><p title="Tip">⟦a⟧ Hello</p><i alt="⟦b⟧">&lt; 1 &amp;</i>'), ['Hello', 'Tip']);
});
