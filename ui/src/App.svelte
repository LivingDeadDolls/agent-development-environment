<script lang="ts">
  import { onMount, tick, untrack } from 'svelte';
  import { provideApp, type AppContext } from './app/context.ts';
  import { scopeLabel } from './app/change-label.ts';
  import type { Source } from './app/sources.ts';
  import { terminalTitle } from './app/terminal-title.ts';
  import { toMessage } from './app/to-message.ts';
  import IconButton from './components/IconButton.svelte';
  import Tooltip from './components/Tooltip.svelte';
  import { backdrop, backdropCss } from './domain/backdrop.ts';
  import { baseName, fileData } from './domain/document.ts';
  import { shownName } from './domain/files.ts';
  import { pageName, withoutHoles } from './domain/page.ts';
  import type { Pane } from './domain/layout.ts';
  import type { MessageCall } from './domain/messages.gen.ts';
  import { diffData } from './domain/patch.ts';
  import { themeCss } from './domain/theme.ts';
  import type { Translate } from './domain/translate.ts';
  import type { Project } from './domain/workspace.ts';
  import Chat from './features/chat/Chat.svelte';
  import ActivityBar from './features/activity-bar/ActivityBar.svelte';
  import AddProject from './features/add-project/AddProject.svelte';
  import MakingView from './features/new-task/MakingView.svelte';
  import NewTaskDialog from './features/new-task/NewTaskDialog.svelte';
  import Browser from './features/browser/Browser.svelte';
  import ChangesPanel from './features/changes/ChangesPanel.svelte';
  import DiffPane from './features/changes/diff/DiffPane.svelte';
  import FilePane from './features/file/FilePane.svelte';
  import HistoryPane from './features/changes/history/HistoryPane.svelte';
  import FilesPanel from './features/files/FilesPanel.svelte';
  import Notices from './features/notices/Notices.svelte';
  import QuitHint from './features/notices/QuitHint.svelte';
  import OutlinePanel from './features/outline/OutlinePanel.svelte';
  import { operations } from './features/palette/operations.ts';
  import { otherwise } from './features/palette/otherwise.ts';
  import Palette from './features/palette/Palette.svelte';
  import { projects, tabs, tasks } from './features/palette/places.ts';
  import { pluginHits } from './features/palette/plugin-hits.ts';
  import SidePanel from './features/panel/SidePanel.svelte';
  import type { PanelView } from './features/panel/view.ts';
  import PluginPage from './features/plugin-page/PluginPage.svelte';
  import PortsPanel from './features/ports/PortsPanel.svelte';
  import AllowDialog from './features/quick/AllowDialog.svelte';
  import { quickItems } from './features/quick/quick-items.ts';
  import { fileItems } from './features/quick-open/file-items.ts';
  import QuickOpen from './features/quick-open/QuickOpen.svelte';
  import SearchPanel from './features/search/SearchPanel.svelte';
  import { settingItems, type Place } from './features/settings/items.ts';
  import SettingsDialog from './features/settings/SettingsDialog.svelte';
  import Sidebar from './features/sidebar/Sidebar.svelte';
  import RunningDialog from './features/tabs/RunningDialog.svelte';
  import TabArea from './features/tabs/TabArea.svelte';
  import type { TabKind } from './features/tabs/kind.ts';
  import Terminal from './features/terminal/Terminal.svelte';
  import UpdateDialog from './features/update/UpdateDialog.svelte';
  import WelcomeDialog from './features/welcome/WelcomeDialog.svelte';
  import WorktreesDialog from './features/worktrees/WorktreesDialog.svelte';

  let props: { app: AppContext } = $props();
  // 起動のときに 1 回だけ渡され、変わらない
  const app = untrack(() => props.app);
  provideApp(app);
  const { format, words, workspace, settings, plugins, documents, pages, panel, updates, quicks } = app;
  const t = format as Translate;
  /** 標準の種類（crates/app-core/src/panes.rs の KINDS と同じ名前）→ その中身。pane.data に、何を見せているかがある */
  const standard: Record<string, (pane: Pane, task: number | null) => TabKind> = {
    terminal: () => ({ view: Terminal, icon: 'terminal', title: (label) => terminalTitle(t, label) }),
    file({ data }) {
      const at = fileData(data);
      const name = at ? shownName(baseName(at.path)) : t('panel-files');
      const dirty = at && workspace.task !== null && documents.isDirty(workspace.task, at.path);
      return { view: FilePane, icon: 'file', title: () => (dirty ? t('file-unsaved', { file: name }) : name), passing: at?.preview };
    },
    browser: ({ id, data }, task) => ({ view: Browser, icon: 'globe', bare: true, keep: true, title: () => pageName(pages.of(`${task}.${id}`, data)) || t('browser-title') }),
    chat: ({ data }) => {
      const agent = plugins.all.find(({ id }) => id === (data as { agent?: string } | null)?.agent);
      return { view: Chat, icon: agent?.icon ? { image: agent.icon } : 'chat', title: ({ title, number }) => (title ? t('tab-command', { command: title, number }) : t('tab-chat', { number })) };
    },
    diff: ({ data }) => ({ view: DiffPane, icon: 'diff', title: () => scopeLabel(t, diffData(data).scope, null) }),
    history: () => ({ view: HistoryPane, icon: 'commit', title: () => t('menu-history') }),
  };
  // 開き直した後も、保存していないものに印を出す
  $effect(() => {
    if (workspace.task !== null) void documents.loadDrafts(workspace.task);
  });
  /** サイドパネルの中身（上のタブの順）。足すときは、ここに 1 つ足し、名前を crates/app-core/src/commands/panel.rs の VIEWS にも足す */
  const views = $derived<PanelView[]>([
    { id: 'files', title: t('panel-files'), icon: 'files', view: FilesPanel },
    { id: 'search', title: t('panel-search'), icon: 'search', view: SearchPanel },
    { id: 'changes', title: t('panel-changes'), icon: 'branch', view: ChangesPanel },
    { id: 'outline', title: t('panel-outline'), icon: 'list', view: OutlinePanel },
    { id: 'ports', title: t('panel-ports'), icon: 'server', view: PortsPanel },
    // プラグインのページのうち、plugin.toml で menu = "panel" としたもの
    ...plugins.pages.filter(({ menu }) => menu === 'panel').map(({ kind, title, icon }) => ({ id: kind, title, icon: icon ? { image: icon } : ('plug' as const), view: PluginPage })),
  ]);
  /** ほかは、プラグインのページ。もう無いものも、名前の代わりに種類を出して、閉じられるようにする。ページが覚えたものに title があれば、それが名前 */
  function pageKind({ kind, data }: Pane): TabKind {
    const page = plugins.pages.find((one) => one.kind === kind);
    const named = (data as { title?: unknown } | null | undefined)?.title;
    return { keep: true, view: PluginPage, icon: page?.icon ? { image: page.icon } : 'plug', title: ({ number }) => (typeof named === 'string' && named) || t('tab-command', { command: page?.title ?? kind, number }) };
  }
  const kindOf = (pane: Pane, task = workspace.task) => (standard[pane.kind] ?? pageKind)(pane, task);
  /** 探す画面で見つかるもの。足すときは、作る関数を機能のフォルダに置き、ここに 1 行足す。同じくらい合うものは、この順に並ぶ */
  const standardSources: Source[] = [tasks(app), tabs(app, kindOf), quickItems(app), projects(app), operations(app), settingItems(app, showSetting), fileItems(app)];
  const sources = $derived([...standardSources, ...plugins.searchers.map((plugin) => pluginHits(app, plugin))]);
  let sidebar = $state<Sidebar>();
  /** 出している画面（探す画面か、ファイルを名前で開く画面か、動いているターミナルの一覧か、worktree の整理か、初めての案内か、設定） */
  let shown = $state<'palette' | 'file-open' | 'terminals' | 'worktrees' | 'welcome' | 'settings' | null>(null);
  /** 設定を開いたときに見せる所 */
  let place = $state.raw<Place>();
  function showSetting(at?: Place) {
    place = at;
    shown = 'settings';
  }
  /** よく使うコマンドの設定を開く。開いているプロジェクトだけのものがあれば、そちらを */
  function editQuicks() {
    const { board, project } = workspace;
    const own = settings.config.projects[board.projects.find(({ id }) => id === project)?.path ?? '']?.commands ?? {};
    showSetting({ page: 'quick', ...(project !== null && Object.keys(own).length > 0 && { project }) });
  }
  /** 残す中身（TabKind の keep）が開いているタスク */
  let kept = $state.raw<number[]>([]);
  /** 描くタスク。開いているものと、残すもの。番号の順に描く（並べ直すと、残した中身が作り直される） */
  const areas = $derived([...new Set([...kept.filter((id) => workspace.board.tasks.some((task) => task.id === id)), ...(workspace.task === null || workspace.making ? [] : [workspace.task])])].toSorted((a, b) => a - b));
  const keep = (task: number, any: boolean) => (kept = [...kept.filter((id) => id !== task), ...(any ? [task] : [])]);
  /** 開いているタスクの並びが、ほかで変わった回数（一覧から止めた、CLI で開いた） */
  let changes = $state(0);
  /** 出している画面を閉じる。キーボードは、戻った所に残す（閉じるとターミナルが取るので、サイドバーの検索欄で打っている続きが、そこに入ってしまう） */
  async function closeShown() {
    const at = document.activeElement;
    shown = null;
    await tick();
    if (at instanceof HTMLElement && at.isConnected) at.focus();
  }
  onMount(() =>
    app.host.onMenu((command) => {
      if (inUse || document.querySelector('dialog[open]')) return;
      if (command === 'settings') showSetting();
      else if (command === 'quick-edit') editQuicks();
      else if (command === 'palette' || command === 'terminals' || command === 'worktrees' || command === 'welcome') shown = command;
      else if (command === 'panel') togglePanel();
      else if (command === 'panel-files') panel.enter('files');
      else if (command === 'panel-search') panel.enter('search');
      else if (command === 'panel-outline') panel.enter('outline');
      else if (command === 'panel-changes') panel.enter('changes');
      else if (command === 'panel-ports') panel.enter('ports');
      else if (command === 'history' && workspace.task !== null) void app.changes.of(workspace.task).port.showHistory(workspace.task).catch((e) => (workspace.error = toMessage(e)));
      else if (command === 'file-open' && workspace.task !== null) shown = command;
    }),
  );
  /** サイドパネルを開く・閉じる。中にあったキーボードは、使っているタブに戻す */
  function togglePanel() {
    const inside = panel.open && document.activeElement?.closest('aside');
    panel.toggle();
    if (inside) workspace.toTerminal();
  }
  /** 設定ファイルとプラグインのフォルダを読み直す */
  function reload() {
    void settings.reload();
    void plugins.load();
  }
  // 設定は、窓に戻るたびに読み直される。リポジトリのファイルが変わっていることもある
  $effect(() => {
    void settings.config;
    void quicks.load(workspace.task);
  });
  onMount(() =>
    app.host.onChange((change) => {
      if (change.kind === 'config') reload();
      else if (change.kind === 'board') void workspace.reload();
      else if (change.kind === 'made') workspace.made(change.stale, change.incomplete);
      else if (change.kind === 'panel') void panel.load();
      else if (change.kind === 'review') app.reviews.changed(change.task);
      else if (change.kind === 'icon') void workspace.loadImage(change.project);
      else if (change.kind === 'layout') changes += Number(change.task === workspace.task);
      else if (change.kind === 'project') void pickWanted();
      else {
        const { task } = change;
        // 足したばかりのタスクかもしれない
        void workspace.reload().then(() => workspace.show(task));
      }
    }),
  );
  /** 外から頼まれた、タスクの無いプロジェクトを選ぶ。画面より先に頼まれていることがあるので、開いたときにも聞く */
  async function pickWanted() {
    const project = await app.host.wantedProject();
    if (project === null) return;
    await workspace.reload();
    workspace.project = project;
    // 画面から追加したときと同じく、続けてタスクを作れるようにする
    if (!document.querySelector('dialog[open]')) sidebar?.newTask();
  }
  onMount(() => void pickWanted());
  /** 今の画面の言語の設定 */
  let spoken = untrack(() => settings.config.general.language);
  // 言語を変えたら、画面の文と、プラグインの文を読み直す
  $effect(() => {
    const { language } = settings.config.general;
    if (language === spoken) return;
    spoken = language;
    void words.load();
    void plugins.load();
  });
  // macOS の通知を押した。タブは、外からの変更として届く
  onMount(() =>
    app.host.onNoticeOpened(async () => {
      // 設定の打ちかけの欄を保存させてから、閉じる
      (document.activeElement as HTMLElement | null)?.blur();
      shown = null;
      await tick();
      workspace.toTerminal();
    }),
  );
  /** 日本語などを変換している途中か。入力欄を離れると、変換は終わる（終わりの出来事が届かないことがある） */
  let composing = false;
  function compose(on: boolean) {
    if (composing !== on) app.host.composing((composing = on));
  }
  const themed = $derived(`${themeCss(settings.config, plugins.all)}\n${backdropCss(settings.config.appearance, settings.background !== null)}`);
  let worn: CSSStyleSheet | null = null;
  // pre: ターミナルは、作るときに色を読む
  $effect.pre(() => {
    const sheet = new CSSStyleSheet();
    sheet.replaceSync(themed);
    // エディターと差分の色分けも、ここに足される
    document.adoptedStyleSheets = [sheet, ...document.adoptedStyleSheets.filter((one) => one !== worn)];
    worn = sheet;
  });
  onMount(() => pages.start());
  /** 穴の所を塗らない形 */
  const clip = $derived(withoutHoles(pages.holes));
  $effect(() => {
    document.documentElement.classList.toggle('holed', !!clip);
  });
  $effect(() => {
    const { animation, status_marks } = settings.config.appearance;
    document.documentElement.classList.toggle('animated', animation);
    document.documentElement.classList.toggle('symbols', status_marks === 'symbol');
    document.documentElement.classList.toggle('blue-orange', settings.config.changes.colors === 'blue-orange');
  });
  /** 設定ファイルの間違いは、直すと消える */
  const error = $derived(workspace.error ?? settings.error);
  // 一覧は、描く前に 1 回だけ読む（main.ts）
  const failed = untrack(() => workspace.error);
  const inUse = failed?.key === ('error-store-in-use' satisfies MessageCall[0]);
  // 初めて開いた人にだけ、案内を出す。前から使っている人には、プロジェクトがある
  if (!failed && !settings.error && settings.config.general.welcome && !workspace.board.projects.length) shown = 'welcome';
  /** 案内を閉じる。もう自分からは出さない（メニューから開ける）。project があれば、その中のタスクを作る画面へ進む */
  function closeWelcome(project: Project | null) {
    if (settings.config.general.welcome) void settings.set('general', { welcome: false });
    void closeShown().then(() => (workspace.creating = project));
  }
  // 設定を読めなければ、確かめない（切ってあるかもしれない）
  onMount(() => void (inUse || updates.start(!settings.error && settings.config.general.check_updates)));
  /** 開いているタスクが無いときの案内。一覧を読めなかったときは、消えたように見えるので「ありません」と書かない */
  const guide = $derived(failed || workspace.board.tasks.length ? 'terminal-none' : workspace.board.projects.length ? 'terminal-no-task' : 'terminal-no-project');
</script>

<!-- WebKit が最初から持つ右クリックメニュー（再読み込み・Web で検索・共有など）は出さない -->
<!-- 戻ってきたときは、設定ファイルやプラグインが直接書き換えられていることがある -->
<svelte:window
  oncontextmenu={(event) => event.preventDefault()}
  onfocus={reload}
  oncompositionstartcapture={() => compose(true)}
  oncompositionendcapture={() => compose(false)}
  onfocusincapture={() => compose(false)}
/>

{#if clip}<div class="ground" style:clip-path={clip}></div>{/if}
{#if settings.background}<img src={settings.background} alt="" style:opacity={backdrop(settings.config.appearance, true).image} style:clip-path={clip} />{/if}
<div class={['app', { wide: workspace.view.now.hidden }]}>
  {#if !inUse}
    <ActivityBar onSettings={(page, item) => showSetting(page && { page, items: item ? [item] : undefined })} />
    <Sidebar bind:this={sidebar} />
  {/if}
  <main class={{ alone: !panel.open }}>
    {#if workspace.task !== null && workspace.making}<MakingView task={workspace.task} making={workspace.making} />{/if}
    {#each areas as task (task)}
      <TabArea {task} active={task === workspace.task} {kindOf} {changes} called={workspace.called} covered={shown !== null || quicks.asking !== null} onKeep={(any) => untrack(() => keep(task, any))} />
    {/each}
    {#if workspace.task === null}
      <div class="title-row" data-tauri-drag-region></div>
      {#if inUse}
        <p role="alert">{t('error-store-in-use')}</p>
      {:else}
        <p>{t(guide)}</p>
      {/if}
    {/if}
  </main>
  {#if !inUse}
    {#if panel.open}<SidePanel {views} />{/if}
    <!-- 開いても閉じても、同じ所にある -->
    <div class="toggle"><IconButton icon="panel-right" size={16} label={panel.open ? t('panel-close') : t('panel-open')} aria-expanded={panel.open} onclick={togglePanel} /></div>
  {/if}
</div>
<Tooltip />
<Notices />
<AddProject />
<QuitHint />
{#if workspace.creating}<NewTaskDialog project={workspace.creating} onClose={() => (workspace.creating = null)} />{/if}
{#if shown === 'palette'}
  <Palette
    {sources}
    otherwise={(text) => otherwise(app, text, (title) => sidebar?.newTask(title))}
    onClose={(run) => void closeShown().then(run).catch((e) => (workspace.error = toMessage(e)))}
  />
{/if}
{#if shown === 'terminals'}<RunningDialog onStop={() => changes++} onClose={closeShown} />{/if}
{#if shown === 'worktrees'}<WorktreesDialog onClose={closeShown} />{/if}
{#if shown === 'welcome'}<WelcomeDialog onClose={closeWelcome} />{/if}
{#if shown === 'settings'}<SettingsDialog at={place} onClose={closeShown} />{/if}
{#if quicks.asking}<AllowDialog quick={quicks.asking.quick} />{/if}
{#if shown === 'file-open' && workspace.task !== null}<QuickOpen task={workspace.task} onClose={closeShown} />{/if}
{#if updates.asking && updates.found}<UpdateDialog version={updates.found} onClose={() => (updates.asking = false)} />{/if}
{#if error && !inUse}
  <div class="error" role="alert" {@attach pages.over}>
    <span>{format(error.key, error.args)}</span>
    <IconButton icon="close" label={t('error-close')} onclick={() => (workspace.error = settings.error = null)} />
  </div>
{/if}

<style>
  /* ブラウザーのページを見せる穴があるときだけ、body の代わりに塗る（app.css） */
  .ground {
    position: fixed;
    inset: 0;
    z-index: -2;
    background: var(--ground);
  }

  img {
    position: fixed;
    inset: 0;
    z-index: -1;
    width: 100%;
    height: 100%;
    object-fit: cover;
  }

  .app {
    position: relative;
    display: flex;
    /* ターミナルが新しい大きさに合わせ直すまでの間、はみ出した分で画面全体のスクロールバーが出ないように。 */
    /* hidden ではなく clip: hidden だと、はみ出したタブを見える所へ送る処理（scrollIntoView）が、画面全体を横にずらす */
    overflow: clip;
    height: 100%;
    /* 中の重なり順（xterm.js の透明な canvas は z-index: 2）を、ここで閉じる。外に漏れると、下のエラーの「×」が押せない */
    isolation: isolate;
  }

  /* 信号機ボタンは、窓の左端から 74px まで。アクティビティバーの幅を引いた値 */
  .wide {
    --lights: 34px;
  }

  .title-row {
    background: var(--bg-veil);
  }

  main {
    position: relative;
    display: flex;
    flex: 1;
    flex-direction: column;
    min-width: 0;
  }

  /* 右上の角の、サイドパネルのボタンの分。パネルを開いていれば、パネルの上に重なる */
  .alone > :global(.title-row) {
    padding-inline-end: 36px;
  }

  .toggle {
    position: absolute;
    top: 0;
    right: var(--space-2);
    display: grid;
    place-items: center;
    height: 35px;
  }

  p {
    display: grid;
    flex: 1;
    place-items: center;
    margin: 0;
    background: var(--panel-veil);
    color: var(--muted);
    font-size: var(--text-m);
  }

  /* プログラムの出力が、そのまま入ることがある */
  .error span {
    overflow-y: auto;
    max-height: 40vh;
    white-space: pre-wrap;
  }

  .error {
    position: fixed;
    bottom: var(--space-4);
    left: 50%;
    display: flex;
    gap: var(--space-2);
    align-items: center;
    max-width: 80%;
    padding: 6px 6px 6px var(--space-3);
    border: 1px solid var(--line);
    border-radius: var(--radius-m);
    background: var(--raised);
    box-shadow: var(--shadow-float);
    color: var(--err);
    font-size: var(--text-m);
    overflow-wrap: anywhere;
    user-select: text;
    transform: translateX(-50%);
  }
</style>
