<script lang="ts">
  import { onMount, tick, untrack } from 'svelte';
  import { getHost, getLayouts, getTranslate, getWorkspace } from '../../app/context.ts';
  import { everySecond } from '../../app/every-second.ts';
  import { toMessage } from '../../app/to-message.ts';
  import Button from '../../components/Button.svelte';
  import { single } from '../../components/clicks.ts';
  import ContextMenu from '../../components/ContextMenu.svelte';
  import IconButton from '../../components/IconButton.svelte';
  import type { MenuItem } from '../../components/MenuList.svelte';
  import { Reorder } from '../../components/reorder.svelte.ts';
  import SearchField from '../../components/SearchField.svelte';
  import { mostUrgent, statusByTask, statusesOf, type Active } from '../../domain/layout.ts';
  import { ARCHIVED, foldedAtFirst, landing, nextAt, PINNED, sectionsOf, spotOf } from '../../domain/sections.ts';
  import type { Task } from '../../domain/workspace.ts';
  import type { SidebarDialog } from './dialog.ts';
  import Edge from './Edge.svelte';
  import RemoveProjectDialog from './RemoveProjectDialog.svelte';
  import RemoveTaskDialog from './RemoveTaskDialog.svelte';
  import type { RowActs } from './row-acts.ts';
  import TaskSection from './TaskSection.svelte';
  import UndoBar from './UndoBar.svelte';

  const t = getTranslate();
  const workspace = getWorkspace();
  const { tidy, view } = workspace;
  let query = $state('');
  const searching = $derived(query.trim() !== '');
  /** 新しいタスクを足す先の、最初の選択 */
  const current = $derived(workspace.board.projects.find((p) => p.id === workspace.project) ?? workspace.board.projects[0]);
  // 探している間は、折りたたんでいても見つかったタスクを見せる
  const sections = $derived(sectionsOf(workspace.board, query).map((section) => ({ ...section, open: searching || !(view.now.folds[section.key] ?? foldedAtFirst(section.key)) })));
  const fold = (key: string, folded: boolean) => view.change({ folds: { ...view.now.folds, [key]: folded } });
  const sectionOf = (task: number) => sections.find(({ tasks }) => tasks.some(({ id }) => id === task));
  /** 見えているタスクの、上からの順。片付けたものは除く */
  const visible = $derived(sections.flatMap(({ key, open, tasks }) => (open && key !== ARCHIVED ? tasks : [])));

  const layouts = getLayouts();
  let active = $state.raw<Active[]>([]);
  onMount(() =>
    everySecond(async () => {
      // 印が出ないだけなので、失敗は知らせない
      const next = await layouts.active().catch(() => []);
      // 変わっていないときは、一覧の全行に読み直させない
      if (JSON.stringify(next) !== JSON.stringify(active)) active = next;
    }),
  );
  /** 開いているタスクの完了とエラーは、タブの側だけに出す（見ている目の前で終わったものが、一瞬だけ出ないように） */
  const statuses = $derived(statusByTask(statusesOf(active), workspace.task));

  let list: HTMLDivElement;
  const projectIds = $derived(sections.flatMap(({ project }) => project?.id ?? []));
  const projectOrder = new Reorder(
    'y',
    () => projectIds,
    () => list.querySelectorAll('section[data-project]'),
    (project, index) => void workspace.moveProject(project, index),
  );
  // 見出しごとに並びをたどらず、印を付けるプロジェクトを先に求める
  const draggedProject = $derived(projectOrder.dragging?.id);
  const projectIndex = $derived(projectOrder.dragging?.index);
  const otherProjects = $derived(projectIds.filter((id) => id !== draggedProject));
  const beforeProject = $derived(projectIndex != null ? otherProjects[projectIndex] : undefined);
  const afterProject = $derived(projectIndex != null && projectIndex >= otherProjects.length ? otherProjects.at(-1) : undefined);
  const projects = {
    press: (event: PointerEvent, id: number) => projectOrder.press(event, id),
    swallow: projectOrder.swallow,
    classes: (id: number) => ({ dragged: draggedProject === id, before: beforeProject === id, after: afterProject === id }),
  };

  /** ドラッグの行き先になるもの。見えている段の見出しとタスクを、上から並べたもの */
  const spots = $derived(sections.flatMap(({ open, tasks }, i) => [spotOf(i), ...(open ? tasks.map(({ id }) => id) : [])]));
  const drawn = () => [...list.querySelectorAll<HTMLElement>('[data-spot]')];
  const rows = new Reorder('y', () => drawn().map(({ dataset }) => Number(dataset.spot)), drawn, drop);
  function landingAt(id: number, index: number) {
    const task = workspace.board.tasks.find((one) => one.id === id);
    const others = spots.filter((spot) => spot !== id);
    const to = task && landing(task, others, index, workspace.board.tasks, sections);
    return to ? { ...to, task, others } : null;
  }
  /** ほかの段に放したら、その段のものにする。 */
  function drop(id: number, index: number) {
    const to = landingAt(id, index);
    if (to?.section === ARCHIVED) archive(to.task);
    else if (to) void tidy.place(to.task, to.section === PINNED, to.before);
  }
  /** ドラッグの印を付ける所 */
  const marked = $derived.by((): Partial<Record<'dragged' | 'before' | 'after', number>> => {
    const { dragging } = rows;
    const to = dragging && dragging.index !== null && landingAt(dragging.id, dragging.index);
    if (!to) return { dragged: dragging?.id };
    const at = Math.max(dragging.index!, 1);
    // 段の終わりに入るときは、次の段の見出しの上ではなく、最後のものの下に出す
    return { dragged: dragging.id, ...(to.others[at] > 0 ? { before: to.others[at] } : { after: to.others[at - 1] }) };
  });

  const acts: RowActs = {
    statusOf: (tasks) => mostUrgent(tasks.map((task) => statuses.get(task))),
    programsOf: (tasks) => [...new Set(active.flatMap(({ task, command }) => (command && tasks.includes(task) ? command : [])))],
    isStop: ({ id }) => id === (workspace.home ? visible[0]?.id : (workspace.task ?? visible[0]?.id)),
    marksOf: (spot) => ({ dragged: marked.dragged === spot, before: marked.before === spot, after: marked.after === spot }),
    press: (event, task) => {
      if (!searching && !(event.target as Element).closest('.tool, input')) rows.press(event, task.id);
    },
    swallow: rows.swallow,
    pick(task) {
      workspace.toTerminal();
      workspace.task = task.id;
    },
    pickProject(project) {
      workspace.toTerminal();
      workspace.project = project;
    },
    // 行が詰まって来るので、ダブルクリックの 2 回目は捨てる
    archive: single(archive),
    restore: single(restore),
    renaming: () => renaming,
    rename: (task) => void rename(task),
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

  function restore(task: Task) {
    void tidy.restore([task.id]);
  }
  /** 開いているタスクを片付けたら、続けて次のものを見られるように、すぐ下（無ければ上）のタスクを開く。 */
  function archive(task: Task) {
    const at = visible.findIndex(({ id }) => id === task.id);
    void tidy.archive([task.id], at < 0 ? null : ((visible[at + 1] ?? visible[at - 1])?.id ?? null));
  }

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
    if (!section || searching || section.key === ARCHIVED || to < 0 || to >= section.tasks.length) return;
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
    if (visible[0]) focusRow(visible[0].id);
  }

  /** 行の間を、矢印のキーで移る。⌥ を付けると、行のほうを動かす。 */
  function onkeydown(event: KeyboardEvent) {
    const at = document.activeElement?.closest<HTMLElement>('[data-task]');
    const task = workspace.board.tasks.find(({ id }) => id === Number(at?.dataset.task));
    const by = { ArrowDown: 1, ArrowUp: -1 }[event.key] as 1 | -1 | undefined;
    if (!task || !at || (!by && event.key !== 'F2')) return;
    event.preventDefault();
    const cards = [...list.querySelectorAll<HTMLElement>('[data-task]')];
    if (!by) void rename(task);
    else if (event.altKey) void shift(task, by);
    else cards[cards.indexOf(at) + by]?.querySelector('button')?.focus();
  }

  /** 右クリックしたタスク */
  let aimed = $state<number | null>(null);
  const menu = $derived.by((): MenuItem[] => {
    const task = workspace.board.tasks.find(({ id }) => id === aimed);
    if (!task) return [];
    const { pinned, archived } = task;
    return [
      ...(archived === null ? [{ label: pinned ? t('task-unpin') : t('task-pin'), onclick: () => void tidy.pin([task.id], !pinned) }] : []),
      archived === null ? { label: t('task-archive'), onclick: () => archive(task) } : { label: t('task-restore'), onclick: () => restore(task) },
      { label: t('task-rename'), onclick: () => void rename(task) },
      { label: t('task-remove'), lined: true, onclick: () => (dialog = { kind: 'remove-task', task }) },
    ];
  });

  // 足したものが、検索や折りたたみで隠れないように
  async function addProject() {
    // メニューからは、選んでいる途中でも頼める
    if (workspace.adding) return;
    query = '';
    const project = await workspace.addProject();
    // 続けて、その中のタスクを作れるように。開いているタスクのプロジェクトに、間違えて作らない
    if (project) workspace.creating = project;
  }
  $effect(() => {
    const { added } = workspace;
    if (!added) return;
    query = '';
    untrack(() => fold(`${added.project}`, false));
  });

  /** 押しても、使っているターミナルからキーボードを奪わない */
  function onmousedown(event: MouseEvent) {
    if (!(event.target instanceof HTMLInputElement)) event.preventDefault();
  }

  let dialog = $state.raw<SidebarDialog | null>(null);
  const onClose = () => (dialog = null);
  /** 新しいタスクを作る画面を出す。プロジェクトが無ければ、先に追加してもらう */
  export function newTask(title = '') {
    if (!current) return void addProject();
    if (title) workspace.draft.title = title;
    workspace.creating = current;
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
      const task = workspace.board.tasks.find(({ id, home }) => id === workspace.task && !home);
      // タスクを開いていれば、「新しいタブ」は、タブの側（TabArea）が受ける
      if (command === 'task-new' || (command === 'tab-new' && workspace.task === null && current)) newTask();
      else if (command === 'project-add') void addProject();
      else if (command === 'sidebar') view.change({ hidden: !view.now.hidden });
      else if (command === 'task-next') void step(1);
      else if (command === 'task-previous') void step(-1);
      else if (!task) return;
      else if (command === 'task-rename') void rename(task);
      else if (command === 'task-pin') void tidy.pin([task.id], !task.pinned);
      else if (command === 'task-archive') void (task.archived === null ? archive(task) : restore(task));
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
    <ContextMenu label={t('task-menu', { task: workspace.board.tasks.find(({ id }) => id === aimed)?.title ?? '' })} items={menu}>
      <!-- svelte-ignore a11y_no_static_element_interactions -->
      <div class="sections steady" bind:this={list} oncontextmenucapture={(event) => (aimed = Number((event.target as Element).closest<HTMLElement>('[data-task]')?.dataset.task) || null)}>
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
    <UndoBar programsOf={acts.programsOf} />
  </nav>
  <Edge {view} />
</div>
{#if dialog?.kind === 'remove-project'}<RemoveProjectDialog project={dialog.project} {onClose} />
{:else if dialog?.kind === 'remove-task'}<RemoveTaskDialog task={dialog.task} {onClose} />{/if}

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
    padding: var(--space-1) 0 0 var(--space-2);
  }
</style>
