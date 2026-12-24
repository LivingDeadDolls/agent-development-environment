import assert from 'node:assert/strict';
import { after, test } from 'node:test';
import { fileURLToPath } from 'node:url';
import { createServer } from 'vite';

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
  const terminal = { font: '', font_size: 1 };
  const settings = { config: { general: {}, appearance: { theme: 'system', background_image: '/1' }, notifications: {}, terminal, tasks: { states: [], archive_after: 0 }, themes: { 1: { title: '1', base: 'dark', colors: {} } } }, error: { key: 'error-settings' } };
  const app = (state: object, updates: object = {}) => ({ format: mark, workspace: Object.assign(new Workspace({ openTask: async () => {} }), state), settings, plugins: { all: [{ themes: [] }], pages: [], iconOf: () => null, actionsOf: () => [], openers: [{ plugin: '1', command: '2', title: '3' }] }, updates: { possible: true, port: {}, ...updates }, layouts: {}, terminals: {}, host: { version: async () => '1', onNoticeOpened: () => () => {}, onNotice: () => () => {} } });
  const settings = { config: { general: {}, appearance: { theme: 'system', background_image: '/1' }, notifications: {}, terminal, themes: { 1: { title: '1', base: 'dark', colors: {} } } }, error: { key: 'error-settings' } };
  const app = (state: object, updates: object = {}) => ({ format: mark, workspace: Object.assign(new Workspace({ openTask: async () => {} }), state), settings, plugins: { all: [{ themes: [] }], pages: [], sidebars: [], iconOf: () => null, actionsOf: () => [], openers: [{ plugin: '1', command: '2', title: '3' }] }, updates: { possible: true, port: {}, ...updates }, layouts: {}, terminals: {}, host: { version: async () => '1', onNoticeOpened: () => () => {}, onNotice: () => () => {} } });
  const drawn = async (component: unknown, props: object): Promise<string> => {
    const { head, body } = await render(component, { props });
    assert.deepEqual(untranslated(head + body), []);
    return body;
  };
  const draw = (state: object) => drawn(App, { app: app(state) });
  const drawPart = async (path: string, props: object, state: object = { canHaveWorktrees: () => true }, updates?: object) => drawn(Scene, { app: app(state, updates), Part: (await vite.ssrLoadModule(path)).default, props });
  // 名前は利用者のデータなので、文字ではなく数字にして見分ける
  const board = { projects: [{ id: 1, name: '1', path: '/1', folder_name: '1', icon: null, group: '' }], tasks: [{ id: 2, project: 1, title: '2', folder: null, pinned: false, archived: null, snoozed: null, unread: true, muted: true, state: 'in-review', note: '', active: 0, parent: null, by_cli: false, auto: false }] };
  assert.match(await draw({ error: { key: 'error-store-in-use' } }), /^(?!.*⟦project-add⟧).*⟦error-store-in-use⟧/s);
  assert.match(await draw({}), /⟦settings-open⟧.*⟦project-add⟧.*⟦terminal-no-project⟧/s);
  assert.match(await draw({ board: { ...board, tasks: [] } }), /⟦terminal-no-task⟧/);
  assert.match(await draw({ board }), /⟦terminal-none⟧/);
  assert.match(await draw({ error: { key: 'error-store-failed' } }), /⟦terminal-none⟧/);
  assert.match(await draw({ board, task: 2, error: { key: 'error-task-unknown' } }), /⟦sidebar-search⟧.*⟦project-add-hint⟧.*⟦task-new⟧.*⟦project-fold⟧.*⟦project-remove⟧.*⟦task-archive-named⟧.*⟦error-task-unknown⟧/s);
  assert.match(await drawPart('/src/features/sidebar/StopDialog.svelte', { tasks: board.tasks, programs: ['1'] }), /⟦task-stop-title⟧.*⟦task-stop-detail⟧.*⟦task-running⟧.*⟦task-stop-submit⟧/s);
  assert.match(await drawPart('/src/features/sidebar/NoteDialog.svelte', { task: board.tasks[0] }), /⟦task-note-title⟧.*⟦task-note-label⟧.*⟦task-note-submit⟧/s);
  assert.match(await drawPart('/src/features/sidebar/SnoozeDialog.svelte', {}), /⟦task-snooze-title⟧.*⟦task-snooze-time⟧.*⟦task-snooze⟧/s);
  const { taskMenu } = await vite.ssrLoadModule('/src/features/sidebar/task-menu.ts');
  const menuOf = (more: object, times = 1) => taskMenu(mark, Array.from({ length: times }, () => ({ ...board.tasks[0], ...more })), { all: [{ ...board.tasks[0], id: 8, title: '8' }], isNew: () => false, states: [], folderOf: () => '' }, {});
  const items = (more: object, times?: number) => drawPart('/src/components/MenuList.svelte', { id: '1', label: '1', items: menuOf(more, times) });
  assert.match(await items({}), /⟦task-pin⟧.*⟦task-archive⟧.*⟦task-snooze⟧.*⟦task-snooze-pick⟧.*⟦task-state⟧.*⟦task-state-none⟧.*⟦task-unread⟧.*⟦task-unmute⟧.*⟦task-rename⟧.*⟦task-note⟧.*⟦task-copy-number⟧.*⟦task-stop⟧.*⟦task-remove⟧/s);
  assert.match(await items({ archived: 1, muted: false }), /^(?!.*⟦task-snooze⟧).*⟦task-restore⟧.*⟦task-mute⟧/s);
  assert.match(await items({ snoozed: 1 }), /⟦task-wake⟧.*⟦task-archive⟧/s);
  assert.match(await items({ pinned: true }, 2), /^(?!.*⟦task-rename⟧).*⟦task-unpin⟧/s);
  // ほかの段と、整理のすぐ後の知らせ
  const [task] = board.tasks;
  const arranged = { ...board, tasks: [{ ...task, pinned: true }, { ...task, id: 3, archived: 1 }, { ...task, id: 4, snoozed: 0 }, { ...task, id: 5, snoozed: 1 }] };
  assert.match(await draw({ board: arranged, view: { now: { hidden: false, width: 1, folds: { archived: false, snoozed: false } } } }), /⟦sidebar-hide⟧.*⟦sidebar-pinned⟧.*⟦task-unread-mark⟧.*⟦task-state-in-review⟧.*⟦task-muted-mark⟧.*⟦sidebar-snoozed⟧.*⟦task-snoozed-until⟧.*⟦task-snoozed-open⟧.*⟦sidebar-archived⟧.*⟦task-restore-named⟧/s);
  assert.match(await draw({ view: { now: { hidden: true, width: 1, folds: {} } } }), /⟦sidebar-show⟧/);
  for (const act of ['archive', 'restore', 'snooze', 'pin', 'unpin', 'state', 'move']) {
    assert.match(await drawPart('/src/features/sidebar/UndoBar.svelte', { programsOf: () => ['1'] }, { tidy: { last: { act, tasks: board.tasks } } }), new RegExp(`⟦undo-${act}⟧${['archive', 'snooze'].includes(act) ? '.*⟦undo-running⟧' : ''}.*⟦undo-submit⟧`, 's'));
  }
  assert.match(await drawPart('/src/features/sidebar/NewTaskDialog.svelte', { project: board.projects[0] }), /⟦task-project⟧.*⟦task-worktree⟧.*⟦task-branch⟧.*⟦task-create⟧/s);
  assert.match(await drawPart('/src/features/sidebar/RemoveTaskDialog.svelte', { tasks: board.tasks }), /⟦task-remove-detail⟧.*⟦task-remove-submit⟧/s);
  assert.match(await drawPart('/src/features/sidebar/RemoveTaskDialog.svelte', { tasks: [{ ...board.tasks[0], folder: '/3' }] }), /⟦task-remove-worktree-detail⟧.*⟦task-remove-worktree⟧/s);
  assert.match(await drawPart('/src/features/sidebar/RemoveProjectDialog.svelte', { project: board.projects[0] }), /⟦project-remove-detail⟧.*⟦project-remove-submit⟧/s);
  const pages = /⟦settings-title⟧.*⟦settings-page-general⟧.*⟦settings-page-appearance⟧.*⟦settings-page-terminal⟧.*⟦settings-page-plugins⟧.*⟦settings-scope-all⟧.*⟦dialog-close⟧.*⟦error-settings⟧.*/s.source;
  const settingsPage = (page?: string) => drawPart('/src/features/settings/SettingsDialog.svelte', { page });
  assert.match(await settingsPage(), new RegExp(`${pages}⟦settings-language⟧.*⟦settings-confirm-close⟧.*⟦settings-file⟧.*⟦settings-update-check⟧.*⟦settings-update-auto⟧`, 's'));
  const section = (updates: object) => drawPart('/src/features/settings/UpdateSection.svelte', {}, undefined, updates);
  assert.match(await section({ possible: false }), /⟦settings-update-unavailable⟧.*disabled.*⟦settings-update-check⟧.*disabled/s);
  assert.match(await section({ checking: true }), /⟦update-checking⟧/);
  assert.match(await section({ result: { key: 'error-update-network' } }), /⟦error-update-network⟧.*⟦settings-update-check⟧/s);
  assert.match(await section({ found: '1' }), /⟦update-found⟧.*⟦update-open⟧/s);
  assert.match(await drawPart('/src/features/update/UpdateDialog.svelte', { version: '1' }), /⟦update-title⟧.*⟦update-detail⟧.*⟦update-submit⟧/s);
  assert.match(await drawPart('/src/features/update/UpdateDialog.svelte', { version: '1' }, undefined, { checking: true }), /disabled.*⟦update-checking⟧/s);
  assert.match(await drawPart('/src/features/notices/Notices.svelte', {}, undefined, { found: '1' }), /⟦update-found⟧.*⟦update-open⟧.*⟦dialog-close⟧/s);
  assert.match(await settingsPage('appearance'), new RegExp(`${pages}⟦settings-theme⟧.*⟦settings-theme-for-light⟧.*⟦settings-theme-for-dark⟧.*⟦settings-section-themes⟧.*⟦settings-theme-edit⟧.*⟦settings-theme-create⟧.*⟦settings-zoom⟧.*⟦settings-animation⟧.*⟦settings-dim⟧`, 's'));
  assert.match(await drawPart('/src/features/settings/ThemeEditor.svelte', { id: '1' }), /⟦settings-theme-back⟧.*⟦settings-theme-name⟧.*⟦settings-color-panel⟧.*⟦settings-color-bright-white⟧.*⟦settings-theme-remove-submit⟧/s);
  assert.match(await settingsPage('terminal'), new RegExp(`${pages}⟦settings-shell⟧.*⟦settings-font⟧.*⟦settings-font-size⟧.*⟦settings-shift-enter⟧.*⟦settings-program-copy⟧`, 's'));
  assert.match(await settingsPage('notifications'), new RegExp(`${pages}⟦tab-blocked⟧.*⟦settings-notice-active⟧.*⟦settings-notice-inactive⟧.*⟦settings-notice-badge⟧.*⟦settings-notice-allow-open⟧`, 's'));
  for (const [page, item] of Object.entries({ shortcuts: 'menu-settings', plugins: 'settings-plugin-add' })) {
    assert.match(await settingsPage(page), new RegExp(`${pages}⟦${item}⟧`, 's'));
  }
  const projectPage = (icon: string | null) => drawPart('/src/features/settings/SettingsDialog.svelte', { page: 'project', project: 1 }, { board: { ...board, projects: [{ ...board.projects[0], icon }] } });
  assert.match(await projectPage(null), /⟦settings-page-project⟧.*⟦settings-project-note⟧.*⟦settings-project-name⟧.*⟦settings-project-icon⟧.*⟦settings-project-icon-none⟧.*⟦settings-project-icon-choose⟧/s);
  assert.match(await projectPage('/3'), /⟦settings-project-icon-remove⟧.*⟦settings-project-icon-choose⟧/s);
  const pane = (id: number) => ({ pane: { id, kind: 'x', number: 1 } });
  const front = { id: 5, root: { split: { id: 6, direction: 'right', ratio: 0.5, children: [pane(3), pane(4)] } }, focused: 3 };
  const kindOf = () => ({ view: () => {}, icon: 'terminal', title: () => mark('tab-title') });
  const tabs = { layout: { groups: [front], active: 5 }, front, zoomed: null, label: () => ({ number: 1, command: null }), badge: () => '8', status: () => 'done', message: () => null };
  assert.match(
    await drawPart('/src/features/tabs/TabStrip.svelte', { kindOf, tabs }),
    /⟦tab-done⟧.*⟦tab-title⟧.*⟦tab-close⟧.*⟦tab-menu⟧.*⟦tab-split⟧.*⟦side-right⟧.*⟦side-left⟧.*⟦side-down⟧.*⟦side-up⟧.*⟦pane-place⟧.*⟦side-up⟧.*⟦pane-detach⟧.*⟦pane-close⟧.*⟦pane-close-others⟧.*⟦group-close⟧.*⟦tab-new⟧/s,
  );
  const view = { task: 2, pane: pane(3).pane, at: { x: 0, y: 0, width: 1, height: 1 }, divided: true, shown: true, kindOf, focused: true };
  assert.match(await drawPart('/src/features/tabs/PaneView.svelte', { ...view, tabs }), /⟦tab-title⟧.*⟦pane-zoom⟧/s);
  assert.match(await drawPart('/src/features/tabs/PaneView.svelte', { ...view, tabs: { ...tabs, zoomed: 3 } }), /⟦pane-unzoom⟧/);
  assert.match(await drawPart('/src/features/tabs/TabList.svelte', { kindOf, tabs }), /⟦tab-list⟧.*⟦tab-title⟧.*⟦tab-close⟧/s);
  assert.match(await drawPart('/src/features/plugin-page/PluginPage.svelte', { kind: '1.2' }), /⟦page-missing⟧/);
  assert.match(await drawPart('/src/features/tabs/RunningDialog.svelte', {}), /⟦running-title⟧.*⟦dialog-close⟧/s);
  assert.match(await drawPart('/src/features/tabs/CloseTabDialog.svelte', { title: '1', count: 1 }), /⟦tab-close-title⟧.*⟦tab-close-detail⟧.*⟦tab-close-submit⟧/s);
  assert.match(await drawPart('/src/features/tabs/CloseTabDialog.svelte', { title: '1', count: 2 }), /⟦group-close-title⟧/);
  assert.match(await drawPart('/src/features/tabs/CloseTabDialog.svelte', { title: '1', count: 2, others: true }), /⟦pane-close-others-title⟧/);
  assert.match(await drawPart('/src/features/terminal/FindBar.svelte', { found: { count: 0, index: 0 } }), /⟦find-label⟧.*⟦find-older⟧.*⟦find-newer⟧.*⟦dialog-close⟧/s);
  assert.match(await drawPart('/src/features/terminal/Stopped.svelte', { reason: { key: 'terminal-lost' } }), /⟦terminal-lost⟧.*⟦terminal-reopen⟧/s);
  assert.match(await drawPart('/src/features/terminal/Stopped.svelte', { reason: { key: 'error-terminal-version', args: { count: 2 } } }), /⟦error-terminal-version⟧.*⟦terminal-replace⟧/s);
});

test('印の無い文字と属性を見つける', () => {
  assert.deepEqual(untranslated('<!--x--><p title="Tip">⟦a⟧ Hello</p><i alt="⟦b⟧">&lt; 1 &amp;</i>'), ['Hello', 'Tip']);
});
