<script lang="ts">
  import { onMount, tick, untrack } from 'svelte';
  import { getHost, getLayouts, getPlugins, getProjects, getSettings, getTerminals, getTranslate, getWorkspace } from '../../app/context.ts';
  import { pluginItems } from '../../app/plugin-items.ts';
  import { toMessage } from '../../app/to-message.ts';
  import Button from '../../components/Button.svelte';
  import { single } from '../../components/clicks.ts';
  import ContextMenu from '../../components/ContextMenu.svelte';
  import IconButton from '../../components/IconButton.svelte';
  import { Reorder } from '../../components/reorder.svelte.ts';
  import SearchField from '../../components/SearchField.svelte';
  import { ARCHIVED, childrenKey, PINNED, spotOf, stateOf } from '../../domain/sections.ts';
  import { filterCount, type Task } from '../../domain/workspace.ts';
  import AddProjectMenu from './AddProjectMenu.svelte';
  import { Chosen } from './chosen.svelte.ts';
  import CloneRow from './CloneRow.svelte';
  import type { SidebarDialog } from './dialog.ts';
  import DropZone from './DropZone.svelte';
  import Edge from './Edge.svelte';
  import GroupDialog from './GroupDialog.svelte';
  import { Listing } from './listing.svelte.ts';
  import { Live } from './live.svelte.ts';
  import MoveOutDialog from './MoveOutDialog.svelte';
  import NoteDialog from './NoteDialog.svelte';
  import PluginRows from './PluginRows.svelte';
  import RemoveProjectDialog from './RemoveProjectDialog.svelte';
  import RemoveTaskDialog from './RemoveTaskDialog.svelte';
  import type { RowActs } from './row-acts.ts';
  import { RowDrag } from './row-drag.svelte.ts';
  import SnoozeDialog from './SnoozeDialog.svelte';
  import StopDialog from './StopDialog.svelte';
  import StopPortDialog from './StopPortDialog.svelte';
  import { taskMenu, type TaskOps } from './task-menu.ts';
  import TaskDetails from './TaskDetails.svelte';
  import TaskSection from './TaskSection.svelte';
  import UndoBar from './UndoBar.svelte';
  import ViewMenu from './ViewMenu.svelte';

  const t = getTranslate();
  const workspace = getWorkspace();
  const settings = getSettings();
  const terminals = getTerminals();
  const host = getHost();
  const plugins = getPlugins();
  const adding = getProjects();
  const { tidy, view } = workspace;
  const live = new Live(getLayouts(), workspace, plugins);
  onMount(() => live.watch());
  let list: HTMLDivElement;
  const listing = new Listing(workspace, settings, live, () => list);
  const manual = $derived(view.now.sort === 'manual');
  const filtering = $derived(filterCount(view.now, workspace.board.projects));
  /** 新しいタスクを足す先の、最初の選択。絞り込んでいれば、出しているものから */
  const current = $derived.by(() => {
    const seen = workspace.board.projects.filter(({ id }) => !view.now.hiddenProjects.includes(id));
    return seen.find(({ id }) => id === workspace.project) ?? seen[0] ?? workspace.board.projects[0];
  });

  const failed = (e: unknown) => (workspace.error = toMessage(e));
  const idsOf = (tasks: Task[]) => tasks.map(({ id }) => id);
  const taskOf = (id: number | null) => workspace.board.tasks.find((task) => task.id === id);
  const chosen = new Chosen(() => listing.shown);
  const projects = new Reorder(
    'y',
    () => listing.sections.flatMap(({ project }) => project?.id ?? []),
    () => list.querySelectorAll('section[data-project]'),
    (project, index) => listing.moveProject(project, index),
  );
  const drag = new RowDrag({
    list: () => list,
    sections: () => listing.sections,
    manual: () => manual,
    all: () => workspace.board.tasks,
    group: chosen.with,
    // ほかの段に放したら、その段のものにする
    drop(tasks, { section, before, parent }) {
      if (section === ARCHIVED) return ops.archive(tasks);
      const state = stateOf(section);
      void tidy.place(tasks, { pinned: section === PINNED, ...(state === null ? {} : { state }), ...(parent === undefined ? {} : { parent }) }, before, manual);
    },
  });

  /** 行った後は、選んだものを忘れる。続けて別のことをするつもりで、前に選んだものまで変えないように */
  function once<A extends unknown[]>(act: (tasks: Task[], ...args: A) => void) {
    return (tasks: Task[], ...args: A) => {
      act(tasks, ...args);
      chosen.clear();
    };
  }
  const ops: TaskOps = {
    pin: once((tasks, on: boolean) => void tidy.pin(idsOf(tasks), on)),
    archive: once((tasks) => void tidy.archive(idsOf(tasks), listing.nextTo(tasks))),
    restore: once((tasks) => void tidy.restore(idsOf(tasks))),
    snooze: once((tasks, until: number) => void tidy.snooze(idsOf(tasks), until, listing.nextTo(tasks))),
    state: once((tasks, state: string) => void tidy.state(idsOf(tasks), state)),
    nest: once((tasks, parent: number | null) => void tidy.nest(idsOf(tasks), parent)),
    set: once((tasks, change) => void workspace.changeTasks(idsOf(tasks), change).catch(failed)),
    choose(task) {
      const under = (id: number): number[] => [id, ...workspace.board.tasks.filter(({ parent }) => parent === id).flatMap((one) => under(one.id))];
      const ids = under(task.id);
      for (const id of ids) if (view.now.folds[childrenKey(id)]) listing.fold(childrenKey(id), false);
      chosen.only(ids);
    },
    rename: (task) => void rename(task),
    look: (task) => void details.open(list.querySelector<HTMLElement>(`[data-task="${task.id}"]`)!),
    copy: host.copy,
    promote: (task) => void workspace.promoteTask(task.id).catch(failed),
    ask: (asked) => (dialog = asked),
  };
  const openLink = (task: Task, url: string) => void terminals.openLink(task.id, 0, url, []).catch(failed);
  const acts: RowActs = {
    isStop: ({ id }) => id === listing.stop,
    isChosen: ({ id }) => chosen.has(id),
    marksOf: drag.marks,
    press(event, task) {
      if (!listing.searching && !(event.target as Element).closest('.tool, input')) drag.press(event, task.id);
    },
    swallow: drag.swallow,
    pick(event, task) {
      if (event.metaKey) return chosen.toggle(task.id);
      if (event.shiftKey) return chosen.extend(task.id, workspace.task);
      chosen.clear();
      workspace.toTerminal();
      workspace.task = task.id;
    },
    show({ task, pane }) {
      workspace.toTerminal();
      void host.showTab(`${task}.${pane}`).catch(failed);
    },
    fold: ({ task, folded }) => listing.fold(childrenKey(task.id), !folded),
    openPage: openLink,
    openPort: (task, port) => openLink(task, `http://localhost:${port}`),
    // 行が詰まって来るので、ダブルクリックの 2 回目は捨てる
    archive: single((task: Task) => ops.archive([task])),
    restore: single((task: Task) => ops.restore([task])),
    renaming: () => renaming,
    rename: ops.rename,
    async renamed(task, title) {
      renaming = null;
      if (title !== null) await workspace.renameTask(task.id, title).catch(failed);
      await tick();
      // ほかの所を押して終えたのなら、そこに残す
      if (document.activeElement !== document.body) return;
      if (typing) typing.focus();
      else listing.focusRow(task.id);
    },
  };

  let details: TaskDetails;
  let renaming = $state<number | null>(null);
  /** 名前を変え始める前に、キーボードのあった所。行だったら null（行は作り直される） */
  let typing: HTMLElement | null = null;
  async function rename(task: Task) {
    typing = list.contains(document.activeElement) ? null : (document.activeElement as HTMLElement | null);
    await listing.reveal(task);
    renaming = task.id;
  }

  /** 検索欄から、見つかった 1 つ目の行へ移る。 */
  function toList(event: KeyboardEvent) {
    if (event.key !== 'ArrowDown' || event.isComposing || event.keyCode === 229) return;
    event.preventDefault();
    // 移った先の行が、同じキーを受け取らないように
    event.stopPropagation();
    if (listing.shown[0]) listing.focusRow(listing.shown[0].id);
  }

  /** 行の間を、矢印のキーで移る。⌥ を付けると行のほうを動かし、⇧ を付けると選ぶ。左右は、分けたタスクをたたむ・広げる。 */
  function onkeydown(event: KeyboardEvent) {
    const at = document.activeElement?.closest<HTMLElement>('[data-task]');
    const task = taskOf(Number(at?.dataset.task));
    if (!task || !at || !['ArrowDown', 'ArrowUp', 'ArrowLeft', 'ArrowRight', 'F2', 'Escape'].includes(event.key)) return;
    event.preventDefault();
    if (event.key === 'F2') return ops.rename(task);
    if (event.key === 'Escape') return chosen.clear();
    if (event.key === 'ArrowLeft' || event.key === 'ArrowRight') {
      const row = listing.sectionOf(task.id)?.rows.find((one) => one.task.id === task.id);
      if (row?.children && row.folded === (event.key === 'ArrowRight')) acts.fold(row);
      else if (row?.parent && event.key === 'ArrowLeft') listing.focusRow(row.parent);
      return;
    }
    const by = event.key === 'ArrowDown' ? 1 : -1;
    if (event.altKey) return void listing.shift(task, by);
    const cards = [...list.querySelectorAll<HTMLElement>('[data-task]')];
    const next = cards[cards.indexOf(at) + by];
    next?.querySelector('button')?.focus();
    if (event.shiftKey && next) chosen.extend(Number(next.dataset.task), task.id);
  }
  function onfocusout({ relatedTarget }: FocusEvent) {
    if (list.contains(relatedTarget as Node | null)) return;
    listing.focused = null;
    if (!list.matches(':hover')) listing.release();
  }
  function onfocusin({ target }: FocusEvent) {
    listing.hold();
    listing.focused = Number((target as Element).closest<HTMLElement>('[data-task]')?.dataset.task) || null;
  }

  /** 右クリックしたタスク。選んだ中の 1 つなら、選んだ全部 */
  let aimed = $state.raw<Task[]>([]);
  function aim({ target }: MouseEvent) {
    const task = taskOf(Number((target as Element).closest<HTMLElement>('[data-task]')?.dataset.task));
    aimed = task ? chosen.with(task) : [];
    if (task && !chosen.has(task.id)) chosen.clear();
  }
  const pathOf = ({ project }: Task) => workspace.board.projects.find(({ id }) => id === project)?.path ?? '';
  const folderOf = (task: Task) => task.folder ?? pathOf(task);
  /** プロジェクトを選ばずに始めたもの。そのプロジェクトのすぐ下に、フォルダがある */
  const isLoose = (task: Task) => task.folder !== null && task.folder.slice(0, task.folder.lastIndexOf('/')) === pathOf(task);
  /** プラグインのコマンドを、そのタスクのフォルダで動かす */
  const run = (task: number, plugin: string, command: string, ...picked: string[]) => void plugins.port.run(plugin, command, task, picked).catch(failed);
  const own = ({ id }: Task) => pluginItems(t, plugins.taskActions, (...called) => run(id, ...called));
  const menu = $derived(taskMenu(t, aimed, { all: workspace.board.tasks, isNew: live.isNew, states: settings.config.tasks.states, folderOf, isLoose, own }, ops));

  /** 最後に見せた、足したもの */
  let shown = untrack(() => workspace.added);
  // 作ったタスクは、開いてから見せる（開いているものは、絞り込みに合わなくても出るので、絞り込みを外さずに済む）。サイドバーを隠していれば、隠したまま
  $effect(() => {
    const { added } = workspace;
    if (!added || added === shown || (added.task && added.task !== workspace.task)) return;
    shown = added;
    untrack(() => (added.task ? void listing.reveal(taskOf(added.task)!, true) : listing.revealProject(added.project)));
  });

  /** 押しても、使っているターミナルからキーボードを奪わない */
  function onmousedown(event: MouseEvent) {
    if (!(event.target instanceof HTMLInputElement)) event.preventDefault();
  }

  let dialog = $state.raw<SidebarDialog | null>(null);
  const onClose = () => (dialog = null);
  /** 新しいタスクを作る画面を出す。プロジェクトが無ければ、先に追加してもらう */
  export function newTask(title = '') {
    if (!current) return void adding.choose();
    if (title) workspace.draft.title = title;
    workspace.creating = current;
  }
  /** 開いたタスクの行を、見える所に出す。サイドバーを隠していれば、隠したまま */
  const follow = () => {
    const task = taskOf(workspace.task);
    if (task) void listing.show(task);
  };
  function step(by: 1 | -1) {
    const next = listing.beside(by);
    if (!next) return;
    workspace.toTerminal();
    workspace.task = next.id;
    follow();
  }
  function travel(by: 1 | -1) {
    if (!workspace.travel(by)) return;
    workspace.toTerminal();
    follow();
  }
  onMount(() =>
    host.onMenu((command) => {
      if (document.querySelector('dialog[open]')) return;
      // タスクを開いていれば、「新しいタブ」は、タブの側（TabArea）が受ける
      if (command === 'task-new' || (command === 'tab-new' && workspace.task === null && current)) return newTask();
      if (command === 'project-add') return void adding.choose();
      if (command === 'project-clone' || command === 'project-new') return void (adding.asking = { kind: command === 'project-clone' ? 'clone' : 'new' });
      if (command === 'sidebar') return view.change({ hidden: !view.now.hidden });
      if (command === 'projects-fold') return listing.toggleAll();
      if (command === 'task-next' || command === 'task-previous') return step(command === 'task-next' ? 1 : -1);
      if (command === 'task-back' || command === 'task-forward') return travel(command === 'task-back' ? -1 : 1);
      const task = taskOf(workspace.task);
      if (!task) return;
      const away = task.archived !== null || task.snoozed !== null;
      if (command === 'task-rename') ops.rename(task);
      else if (command === 'task-pin') ops.pin([task], !task.pinned);
      else if (command === 'task-archive') (away ? ops.restore : ops.archive)([task]);
      else if (command === 'task-snooze') ops.ask({ kind: 'snooze', tasks: [task] });
      else if (command === 'task-unread') ops.set([task], { unread: true });
      else if (command === 'task-note') ops.ask({ kind: 'note', task });
      else if (command === 'task-stop') ops.ask({ kind: 'stop', tasks: [task] });
      else if (command === 'task-remove') ops.ask({ kind: 'remove-task', tasks: [task] });
      else if (command === 'task-reveal') void listing.reveal(task);
      else if (command === 'task-up' || command === 'task-down') void listing.shift(task, command === 'task-up' ? -1 : 1);
    }),
  );
</script>

<svelte:window onblur={listing.release} />

<div class="sidebar" style:width={view.now.hidden ? '0' : `${view.now.width}px`}>
  <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
  <nav aria-label={t('sidebar-label')} hidden={view.now.hidden} {onmousedown} {onkeydown}>
    <div class="title-row title" data-tauri-drag-region>
      <h1 data-tauri-drag-region>{t('app-name')}</h1>
      {#if workspace.board.projects.length}<ViewMenu onFoldAll={(folded) => listing.foldAll(folded)} />{/if}
    </div>
    {#if workspace.board.projects.length}
      <div class="tools">
        <SearchField label={t('sidebar-search')} bind:value={listing.query} onkeydown={toList} />
        <AddProjectMenu first={false} />
        <IconButton icon="compose" size={16} label={t('task-new')} onclick={() => newTask()} />
      </div>
    {/if}
    {#if filtering}
      <div class="filtering">
        {t('view-filtering', { count: filtering })}
        <Button label={t('view-filter-clear')} size="small" onclick={() => view.change({ filters: [], hiddenProjects: [] })} />
      </div>
    {/if}
    <ContextMenu label={t('task-menu', { task: aimed[0]?.title ?? '' })} items={menu}>
      <!-- svelte-ignore a11y_no_static_element_interactions -->
      <div class="sections" bind:this={list} oncontextmenucapture={aim} onpointerenter={listing.hold} onpointerleave={listing.release} {onfocusin} {onfocusout}>
        {#each listing.sections as section, i (section.key)}
          <TaskSection {section} spot={spotOf(i)} searching={listing.searching} {projects} {live} {acts} onToggle={() => listing.fold(section.key, section.open)} onDialog={(d) => (dialog = d)} />
        {:else}
          {#if workspace.board.projects.length}
            <p>{t('sidebar-search-none')}</p>
          {:else}
            <!-- プロジェクトが 1 つもないときは、追加のボタンだけを出す -->
            <AddProjectMenu first />
          {/if}
        {/each}
      </div>
    </ContextMenu>
    <UndoBar programsOf={live.programsOf} />
    {#each adding.clones as clone (clone.id)}<CloneRow {clone} />{/each}
    {#if !view.now.hidden}{#each plugins.sidebars as plugin (plugin.id)}<PluginRows {plugin} />{/each}{/if}
    <DropZone />
  </nav>
  <Edge {view} />
</div>
<TaskDetails bind:this={details} {live} {acts} onDialog={(d) => (dialog = d)} />
{#if dialog?.kind === 'remove-project'}<RemoveProjectDialog project={dialog.project} {onClose} />
{:else if dialog?.kind === 'move-out'}<MoveOutDialog task={dialog.task} {onClose} />
{:else if dialog?.kind === 'remove-task'}<RemoveTaskDialog tasks={dialog.tasks} {onClose} />
{:else if dialog?.kind === 'note'}<NoteDialog task={dialog.task} {onClose} />
{:else if dialog?.kind === 'stop-port'}<StopPortDialog port={dialog.port} {onClose} />
{:else if dialog?.kind === 'group'}<GroupDialog projects={dialog.projects} {onClose} />
{:else if dialog?.kind === 'snooze'}<SnoozeDialog onSnooze={(until) => dialog?.kind === 'snooze' && ops.snooze(dialog.tasks, until)} {onClose} />
{:else if dialog?.kind === 'stop'}<StopDialog tasks={dialog.tasks} programs={live.programsOf(idsOf(dialog.tasks))} {onClose} />{/if}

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

  .filtering {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 0 var(--space-2) var(--space-2) var(--space-4);
    color: var(--muted);
    font-size: var(--text-s);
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
