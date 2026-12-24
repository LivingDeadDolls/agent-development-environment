<script lang="ts">
  import { onMount, tick } from 'svelte';
  import { getHost, getLayouts, getPlugins, getTranslate, getWorkspace } from '../../app/context.ts';
  import { everySecond } from '../../app/every-second.ts';
  import Button from '../../components/Button.svelte';
  import IconButton from '../../components/IconButton.svelte';
  import { Reorder } from '../../components/reorder.svelte.ts';
  import SearchField from '../../components/SearchField.svelte';
  import { mostUrgent, type Status } from '../../domain/layout.ts';
  import { filterProjects } from '../../domain/project-filter.ts';
  import type { SidebarDialog } from './dialog.ts';
  import NewTaskDialog from './NewTaskDialog.svelte';
  import PluginRows from './PluginRows.svelte';
  import ProjectGroup from './ProjectGroup.svelte';
  import RemoveProjectDialog from './RemoveProjectDialog.svelte';
  import RemoveTaskDialog from './RemoveTaskDialog.svelte';
  import RenameTaskDialog from './RenameTaskDialog.svelte';

  const t = getTranslate();
  const workspace = getWorkspace();
  const plugins = getPlugins();
  let query = $state('');
  const searching = $derived(query.trim() !== '');
  /** タスクを折りたたんでいるプロジェクト。shortcut: アプリを開き直すと全部開く。覚えてほしくなったら、一覧と一緒に保存する */
  let folded = $state.raw<number[]>([]);
  /** 新しいタスクを足す先の、最初の選択 */
  const current = $derived(workspace.board.projects.find((p) => p.id === workspace.project) ?? workspace.board.projects[0]);
  // 探している間は、折りたたんでいても見つかったタスクを見せる
  const groups = $derived(filterProjects(workspace.board, query).map((g) => ({ ...g, open: searching || !folded.includes(g.project.id) })));
  const unfold = (project: number) => (folded = folded.filter((id) => id !== project));

  const layouts = getLayouts();
  let statuses = $state.raw<[number, Status][]>([]);
  // 印が出ないだけなので、失敗は知らせない
  onMount(() => everySecond(async () => void (statuses = await layouts.statuses().catch(() => []))));
  /** タスクのどれかの中の状態。開いているタスクの完了とエラーは、タブの側だけに出す（見ている目の前で終わったものが、一瞬だけ出ないように） */
  const statusOf = (tasks: number[]) =>
    mostUrgent(statuses.filter(([task, status]) => tasks.includes(task) && (task !== workspace.task || status === 'working' || status === 'blocked')).map(([, status]) => status));

  let list: HTMLDivElement;
  const reorder = new Reorder(
    'y',
    () => groups.map((g) => g.project.id),
    () => list.children,
    (project, index) => void workspace.moveProject(project, index),
  );

  // 足したものが、検索や折りたたみで隠れないように
  async function addProject() {
    // メニューからは、選んでいる途中でも頼める
    if (workspace.adding) return;
    query = '';
    const project = await workspace.addProject();
    // 続けて、その中のタスクを作れるように。開いているタスクのプロジェクトに、間違えて作らない
    if (project) dialog = { kind: 'new-task', project };
  }
  function reveal(project: number) {
    query = '';
    unfold(project);
  }

  /** 押しても、使っているターミナルからキーボードを奪わない */
  function onmousedown(event: MouseEvent) {
    if (!(event.target instanceof HTMLInputElement)) event.preventDefault();
  }

  let dialog = $state.raw<SidebarDialog | null>(null);
  const onClose = () => (dialog = null);
  /** 新しいタスクを作る画面を出す。プロジェクトが無ければ、先に追加してもらう */
  export function newTask(title = '', project = current) {
    if (project) dialog = { kind: 'new-task', project, title };
    else void addProject();
  }
  /** 並んでいる順で、隣のタスクを開く。端の次は、反対の端。折りたたんだ中のものは、広げて見せる */
  async function step(by: 1 | -1) {
    const all = groups.flatMap(({ tasks }) => tasks);
    const at = all.findIndex(({ id }) => id === workspace.task);
    const next = all.at(at < 0 ? (by > 0 ? 0 : -1) : (at + by) % all.length);
    if (!next) return;
    unfold(next.project);
    workspace.toTerminal();
    workspace.task = next.id;
    await tick();
    list.querySelector('.task[aria-current="true"]')?.scrollIntoView({ block: 'nearest' });
  }
  const host = getHost();
  onMount(() =>
    host.onMenu((command) => {
      if (document.querySelector('dialog[open]')) return;
      // タスクを開いていれば、「新しいタブ」は、タブの側（TabArea）が受ける
      if (command === 'task-new' || (command === 'tab-new' && workspace.task === null && current)) newTask();
      else if (command === 'project-add') void addProject();
      else if (command === 'task-next') void step(1);
      else if (command === 'task-previous') void step(-1);
      else if (command === 'task-rename' || command === 'task-remove') {
        const task = workspace.board.tasks.find(({ id }) => id === workspace.task);
        if (task) dialog = { kind: command === 'task-rename' ? 'rename-task' : 'remove-task', task };
      }
    }),
  );
</script>

<!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
<nav aria-label={t('sidebar-label')} {onmousedown}>
  <div class="title-row title" data-tauri-drag-region>
    <h1 data-tauri-drag-region>{t('app-name')}</h1>
  </div>
  {#if workspace.board.projects.length}
    <div class="tools">
      <SearchField label={t('sidebar-search')} bind:value={query} />
      <IconButton icon="folder-plus" size={16} label={t('project-add-hint')} disabled={workspace.adding} onclick={addProject} />
      <IconButton icon="compose" size={16} label={t('task-new')} onclick={() => newTask()} />
    </div>
  {/if}
  <div class="projects" bind:this={list}>
    {#each groups as { project, tasks, open } (project.id)}
      <ProjectGroup {project} {tasks} {open} {searching} {reorder} {statusOf} onToggle={() => (open ? (folded = [...folded, project.id]) : unfold(project.id))} onDialog={(d) => (dialog = d)} />
    {:else}
      {#if workspace.board.projects.length}
        <p>{t('sidebar-search-none')}</p>
      {:else}
        <!-- プロジェクトが 1 つもないときは、追加のボタンだけを出す -->
        <Button icon="folder-plus" size="wide" label={t('project-add')} data-tooltip={t('project-add-hint')} disabled={workspace.adding} onclick={addProject} />
      {/if}
    {/each}
  </div>
  {#each plugins.sidebars as plugin (plugin.id)}<PluginRows {plugin} />{/each}
</nav>
{#if dialog?.kind === 'new-task'}<NewTaskDialog project={dialog.project} title={dialog.title} onCreate={reveal} {onClose} />
{:else if dialog?.kind === 'remove-project'}<RemoveProjectDialog project={dialog.project} {onClose} />
{:else if dialog?.kind === 'rename-task'}<RenameTaskDialog task={dialog.task} {onClose} />
{:else if dialog?.kind === 'remove-task'}<RemoveTaskDialog task={dialog.task} {onClose} />{/if}

<style>
  nav {
    display: flex;
    flex: none;
    flex-direction: column;
    box-sizing: border-box;
    width: 260px;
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

  .projects {
    flex: 1;
    overflow-y: auto;
    padding: var(--space-1) var(--space-2) 0;
  }
</style>
