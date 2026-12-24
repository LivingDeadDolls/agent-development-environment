<script lang="ts">
  import { onMount, tick } from 'svelte';
  import { getHost, getLayouts, getPlugins, getSettings, getTranslate, getWorkspace } from '../../app/context.ts';
  import { everySecond } from '../../app/every-second.ts';
  import { toMessage } from '../../app/to-message.ts';
  import Button from '../../components/Button.svelte';
  import { single } from '../../components/clicks.ts';
  import ContextMenu from '../../components/ContextMenu.svelte';
  import IconButton from '../../components/IconButton.svelte';
  import { Reorder } from '../../components/reorder.svelte.ts';
  import SearchField from '../../components/SearchField.svelte';
  import { mostUrgent, type Active } from '../../domain/layout.ts';
  import { ARCHIVED, foldedAtFirst, nextAt, PINNED, sectionsOf, SNOOZED, spotOf } from '../../domain/sections.ts';
  import type { Task } from '../../domain/workspace.ts';
  import { Chosen } from './chosen.svelte.ts';
  import type { SidebarDialog } from './dialog.ts';
  import Edge from './Edge.svelte';
  import NewTaskDialog from './NewTaskDialog.svelte';
  import NoteDialog from './NoteDialog.svelte';
  import PluginRows from './PluginRows.svelte';
  import RemoveProjectDialog from './RemoveProjectDialog.svelte';
  import RemoveTaskDialog from './RemoveTaskDialog.svelte';
  import type { RowActs } from './row-acts.ts';
  import { RowDrag } from './row-drag.svelte.ts';
  import SnoozeDialog from './SnoozeDialog.svelte';
  import StopDialog from './StopDialog.svelte';
  import { taskMenu, type TaskOps } from './task-menu.ts';
  import TaskSection from './TaskSection.svelte';
  import UndoBar from './UndoBar.svelte';

  const t = getTranslate();
  const workspace = getWorkspace();
  const settings = getSettings();
  const host = getHost();
  const { tidy, view } = workspace;
  const plugins = getPlugins();
  let query = $state('');
  const searching = $derived(query.trim() !== '');
  /** 新しいタスクを足す先の、最初の選択 */
  const current = $derived(workspace.board.projects.find((p) => p.id === workspace.project) ?? workspace.board.projects[0]);
  // 探している間は、折りたたんでいても見つかったタスクを見せる
  const sections = $derived(sectionsOf(workspace.board, query).map((section) => ({ ...section, open: searching || !(view.now.folds[section.key] ?? foldedAtFirst(section.key)) })));
  const fold = (key: string, folded: boolean) => view.change({ folds: { ...view.now.folds, [key]: folded } });
  const sectionOf = (task: number) => sections.find(({ tasks }) => tasks.some(({ id }) => id === task));
  const shown = $derived(sections.flatMap(({ open, tasks }) => (open ? tasks : [])));
  /** 見えているタスクのうち、一覧から除いていないもの */
  const waiting = $derived(shown.filter(({ archived, snoozed }) => archived === null && snoozed === null));

  const layouts = getLayouts();
  let active = $state.raw<Active[]>([]);
  // 印が出ないだけなので、失敗は知らせない
  onMount(() => everySecond(async () => void (active = await layouts.active().catch(() => []))));
  /** 作業の状態の印。開いているタスクの完了とエラーは、タブの側だけに出す（見ている目の前で終わったものが、一瞬だけ出ないように） */
  const statusOf = (tasks: number[]) => mostUrgent(active.flatMap(({ task, status }) => (status && tasks.includes(task) && (task !== workspace.task || status === 'working' || status === 'blocked') ? status : [])));
  const programsOf = (tasks: number[]) => [...new Set(active.flatMap(({ task, command }) => (command && tasks.includes(task) ? command : [])))];
  const isNew = ({ id, unread }: Task) => unread || ['done', 'error'].includes(statusOf([id]) ?? '');

  let list: HTMLDivElement;
  const chosen = new Chosen(() => shown);
  const projects = new Reorder(
    'y',
    () => sections.flatMap(({ project }) => project?.id ?? []),
    () => list.querySelectorAll('section[data-project]'),
    (project, index) => void workspace.moveProject(project, index),
  );
  const drag = new RowDrag({
    list: () => list,
    sections: () => sections,
    all: () => workspace.board.tasks,
    group: chosen.with,
    // ほかの段に放したら、その段のものにする
    drop(tasks, { section, before }) {
      if (section === ARCHIVED) ops.archive(tasks);
      else void tidy.place(tasks, section === PINNED, before);
    },
  });

  const idsOf = (tasks: Task[]) => tasks.map(({ id }) => id);
  /** 開いているタスクを一覧から除いたら、続けて次のものを見られるように、すぐ下（無ければ上）のものを開く。 */
  function nextTo(tasks: Task[]): number | null {
    const at = waiting.findIndex(({ id }) => id === workspace.task);
    const left = (task: Task) => !tasks.some(({ id }) => id === task.id);
    return at < 0 ? null : ((waiting.slice(at).find(left) ?? waiting.slice(0, at).findLast(left))?.id ?? null);
  }
  /** 行った後は、選んだものを忘れる。続けて別のことをするつもりで、前に選んだものまで変えないように */
  function once<A extends unknown[]>(act: (tasks: Task[], ...args: A) => void) {
    return (tasks: Task[], ...args: A) => {
      act(tasks, ...args);
      chosen.clear();
    };
  }
  const ops: TaskOps = {
    pin: once((tasks, on: boolean) => void tidy.pin(idsOf(tasks), on)),
    archive: once((tasks) => void tidy.archive(idsOf(tasks), nextTo(tasks))),
    restore: once((tasks) => void tidy.restore(idsOf(tasks))),
    snooze: once((tasks, until: number) => void tidy.snooze(idsOf(tasks), until, nextTo(tasks))),
    state: once((tasks, state: string) => void tidy.state(idsOf(tasks), state)),
    set: once((tasks, change) => void workspace.changeTasks(idsOf(tasks), change).catch((e) => (workspace.error = toMessage(e)))),
    rename: (task) => void rename(task),
    copy: (text) => host.copy(text),
    ask: (asked) => (dialog = asked),
  };
  const acts: RowActs = {
    statusOf,
    programsOf,
    isNew,
    isStop: ({ id }) => id === (workspace.task ?? shown[0]?.id),
    isChosen: ({ id }) => chosen.has(id),
    marksOf: drag.marks,
    press(event, task) {
      if (!searching && !(event.target as Element).closest('.tool, input')) drag.press(event, task.id);
    },
    swallow: drag.swallow,
    pick(event, task) {
      if (event.metaKey) return chosen.toggle(task.id);
      if (event.shiftKey) return chosen.extend(task.id, workspace.task);
      chosen.clear();
      workspace.toTerminal();
      workspace.task = task.id;
    },
    // 行が詰まって来るので、ダブルクリックの 2 回目は捨てる
    archive: single((task: Task) => ops.archive([task])),
    restore: single((task: Task) => ops.restore([task])),
    renaming: () => renaming,
    rename: ops.rename,
    async renamed(task, title) {
      renaming = null;
      if (title !== null) await workspace.renameTask(task.id, title).catch((e) => (workspace.error = toMessage(e)));
      await tick();
      // ほかの所を押して終えたのなら、そこに残す
      if (document.activeElement !== document.body) return;
      if (typing) typing.focus();
      else focusRow(task.id);
    },
  };

  let renaming = $state<number | null>(null);
  /** 名前を変え始める前に、キーボードのあった所。行だったら null（行は作り直される） */
  let typing: HTMLElement | null = null;
  async function rename(task: Task) {
    typing = list.contains(document.activeElement) ? null : (document.activeElement as HTMLElement | null);
    await reveal(task);
    renaming = task.id;
  }

  /** タスクの行を、見える所に出す。 */
  async function reveal(task: Task) {
    if (view.now.hidden) view.change({ hidden: false });
    if (!sectionOf(task.id)) query = '';
    const section = sectionOf(task.id);
    if (section && !section.open) fold(section.key, false);
    await tick();
    list.querySelector(`[data-task="${task.id}"]`)?.scrollIntoView({ block: 'nearest' });
  }

  /** 同じ段の中で、1 つ上か下に動かす。 */
  async function shift(task: Task, by: 1 | -1) {
    const section = sectionOf(task.id);
    const to = section ? section.tasks.indexOf(task) + by : -1;
    // 時刻の順に並ぶ段では、動かせない
    if (!section || searching || [SNOOZED, ARCHIVED].includes(section.key) || to < 0 || to >= section.tasks.length) return;
    const focused = list.contains(document.activeElement);
    await tidy.move([task.id], nextAt(section, task.id, to, workspace.board.tasks));
    await reveal(task);
    if (focused) focusRow(task.id);
  }
  const focusRow = (task: number) => list.querySelector<HTMLElement>(`[data-task="${task}"] button`)?.focus();

  /** 検索欄から、見つかった 1 つ目の行へ移る。 */
  function toList(event: KeyboardEvent) {
    if (event.key !== 'ArrowDown' || event.isComposing || event.keyCode === 229) return;
    event.preventDefault();
    // 移った先の行が、同じキーを受け取らないように
    event.stopPropagation();
    if (shown[0]) focusRow(shown[0].id);
  }

  /** 行の間を、矢印のキーで移る。⌥ を付けると行のほうを動かし、⇧ を付けると選ぶ。 */
  function onkeydown(event: KeyboardEvent) {
    const at = document.activeElement?.closest<HTMLElement>('[data-task]');
    const task = workspace.board.tasks.find(({ id }) => id === Number(at?.dataset.task));
    const by = { ArrowDown: 1, ArrowUp: -1 }[event.key] as 1 | -1 | undefined;
    if (!task || !at || (!by && !['F2', 'Escape'].includes(event.key))) return;
    event.preventDefault();
    if (event.key === 'F2') return ops.rename(task);
    if (!by) return chosen.clear();
    if (event.altKey) return void shift(task, by);
    const cards = [...list.querySelectorAll<HTMLElement>('[data-task]')];
    const next = cards[cards.indexOf(at) + by];
    next?.querySelector('button')?.focus();
    if (event.shiftKey && next) chosen.extend(Number(next.dataset.task), task.id);
  }

  /** 右クリックしたタスク。選んだ中の 1 つなら、選んだ全部 */
  let aimed = $state.raw<Task[]>([]);
  function aim({ target }: MouseEvent) {
    const id = Number((target as Element).closest<HTMLElement>('[data-task]')?.dataset.task);
    const task = workspace.board.tasks.find((one) => one.id === id);
    aimed = task ? chosen.with(task) : [];
    if (task && !chosen.has(id)) chosen.clear();
  }
  const folderOf = ({ project, folder }: Task) => folder ?? workspace.board.projects.find(({ id }) => id === project)?.path ?? '';
  const menu = $derived(taskMenu(t, aimed, { isNew, states: settings.config.tasks.states, folderOf }, ops));

  // 足したものが、検索や折りたたみで隠れないように
  async function addProject() {
    // メニューからは、選んでいる途中でも頼める
    if (workspace.adding) return;
    query = '';
    const project = await workspace.addProject();
    // 続けて、その中のタスクを作れるように。開いているタスクのプロジェクトに、間違えて作らない
    if (project) dialog = { kind: 'new-task', project };
  }
  function show(project: number) {
    query = '';
    fold(`${project}`, false);
  }

  /** 押しても、使っているターミナルからキーボードを奪わない */
  function onmousedown(event: MouseEvent) {
    if (!(event.target instanceof HTMLInputElement)) event.preventDefault();
  }

  let dialog = $state.raw<SidebarDialog | null>(null);
  const onClose = () => (dialog = null);
  /** 新しいタスクを作る画面を出す。プロジェクトが無ければ、先に追加してもらう */
  export function newTask(title = '') {
    if (current) dialog = { kind: 'new-task', project: current, title };
    else void addProject();
  }
  /** 並んでいる順で、隣のタスクを開く（片付けたものは飛ばす）。端の次は、反対の端。折りたたんだ中のものは、広げて見せる */
  async function step(by: 1 | -1) {
    const all = sections.flatMap(({ key, tasks }) => (key === ARCHIVED ? [] : tasks));
    const at = all.findIndex(({ id }) => id === workspace.task);
    const next = all.at(at < 0 ? (by > 0 ? 0 : -1) : (at + by) % all.length);
    if (!next) return;
    workspace.toTerminal();
    workspace.task = next.id;
    await reveal(next);
  }
  const host = getHost();
  onMount(() =>
    host.onMenu((command) => {
      if (document.querySelector('dialog[open]')) return;
      const task = workspace.board.tasks.find(({ id }) => id === workspace.task);
      const away = !!task && (task.archived !== null || task.snoozed !== null);
      if (command === 'sidebar') view.change({ hidden: !view.now.hidden });
      else if (command === 'task-next') void step(1);
      else if (command === 'task-previous') void step(-1);
      // 「新しいタブ」は、タスクを開いていれば、タブの側（TabArea）が受ける
      else if (!task) dialog = command === 'tab-new' && current ? { kind: 'new-task', project: current } : dialog;
      else if (command === 'task-rename') ops.rename(task);
      else if (command === 'task-pin') ops.pin([task], !task.pinned);
      else if (command === 'task-archive') (away ? ops.restore : ops.archive)([task]);
      else if (command === 'task-snooze') ops.ask({ kind: 'snooze', tasks: [task] });
      else if (command === 'task-unread') ops.set([task], { unread: true });
      else if (command === 'task-note') ops.ask({ kind: 'note', task });
      else if (command === 'task-stop') ops.ask({ kind: 'stop', tasks: [task] });
      else if (command === 'task-up' || command === 'task-down') void shift(task, command === 'task-up' ? -1 : 1);
    }),
  );
</script>

<div class="sidebar" style:width={view.now.hidden ? '0' : `${view.now.width}px`}>
  <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
  <nav aria-label={t('sidebar-label')} hidden={view.now.hidden} {onmousedown} {onkeydown}>
    <div class="title-row title" data-tauri-drag-region>
      <h1 data-tauri-drag-region>{t('app-name')}</h1>
    </div>
    {#if workspace.board.projects.length}
      <div class="tools">
        <SearchField label={t('sidebar-search')} bind:value={query} onkeydown={toList} />
        <IconButton icon="folder-plus" size={16} label={t('project-add-hint')} disabled={workspace.adding} onclick={addProject} />
        <IconButton icon="compose" size={16} label={t('task-new')} onclick={() => newTask()} />
      </div>
    {/if}
    <ContextMenu label={t('task-menu', { task: aimed[0]?.title ?? '' })} items={menu}>
      <!-- svelte-ignore a11y_no_static_element_interactions -->
      <div class="sections" bind:this={list} oncontextmenucapture={aim}>
        {#each sections as { open, ...section }, i (section.key)}
          <TaskSection {section} {open} spot={spotOf(i)} {searching} {projects} {acts} onToggle={() => fold(section.key, open)} onDialog={(d) => (dialog = d)} />
        {:else}
          {#if workspace.board.projects.length}
            <p>{t('sidebar-search-none')}</p>
          {:else}
            <!-- プロジェクトが 1 つもないときは、追加のボタンだけを出す -->
            <Button icon="folder-plus" size="wide" label={t('project-add')} data-tooltip={t('project-add-hint')} disabled={workspace.adding} onclick={addProject} />
          {/if}
        {/each}
      </div>
    </ContextMenu>
    <UndoBar {programsOf} />
    {#each plugins.sidebars as plugin (plugin.id)}<PluginRows {plugin} />{/each}
  </nav>
  <Edge {view} />
</div>
{#if dialog?.kind === 'new-task'}<NewTaskDialog project={dialog.project} title={dialog.title} onCreate={show} {onClose} />
{:else if dialog?.kind === 'remove-project'}<RemoveProjectDialog project={dialog.project} {onClose} />
{:else if dialog?.kind === 'remove-task'}<RemoveTaskDialog tasks={dialog.tasks} {onClose} />
{:else if dialog?.kind === 'note'}<NoteDialog task={dialog.task} {onClose} />
{:else if dialog?.kind === 'snooze'}<SnoozeDialog onSnooze={(until) => dialog?.kind === 'snooze' && ops.snooze(dialog.tasks, until)} {onClose} />
{:else if dialog?.kind === 'stop'}<StopDialog tasks={dialog.tasks} programs={programsOf(idsOf(dialog.tasks))} {onClose} />{/if}

<style>
  .sidebar {
    position: relative;
    flex: none;
  }

  nav:not([hidden]) {
    display: flex;
    flex-direction: column;
    box-sizing: border-box;
    height: 100%;
    border-inline-end: 1px solid var(--line);
    background: var(--bg-veil);
  }

  /* 左は信号機ボタンの分（窓の左端から 14〜74px）を空ける。アクティビティバーの幅を引いた値 */
  .title {
    padding: 0 var(--space-2) 0 34px;
  }

  .tools {
    display: flex;
    gap: var(--space-1);
    align-items: center;
    padding: var(--space-1) var(--space-2) var(--space-2);
  }

  p {
    margin: 0;
    padding: var(--space-3) var(--space-2);
    color: var(--muted);
    font-size: var(--text-m);
  }

  h1 {
    flex: 1;
    overflow: hidden;
    margin: 0;
    color: var(--muted);
    font-size: var(--text-m);
    font-weight: 600;
    letter-spacing: 0.1em;
    text-align: center;
    text-overflow: ellipsis;
    text-transform: uppercase;
    white-space: nowrap;
  }

  .sections {
    flex: 1;
    overflow-y: auto;
    padding: var(--space-1) var(--space-2) 0;
  }
</style>
