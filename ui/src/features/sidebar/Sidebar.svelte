<script lang="ts">
  import { getTranslate, getWorkspace } from '../../app/context.ts';
  import Button from '../../components/Button.svelte';
  import IconButton from '../../components/IconButton.svelte';
  import { Reorder } from '../../components/reorder.svelte.ts';
  import SearchField from '../../components/SearchField.svelte';
  import { filterProjects } from '../../domain/project-filter.ts';
  import type { SidebarDialog } from './dialog.ts';
  import NewTaskDialog from './NewTaskDialog.svelte';
  import ProjectGroup from './ProjectGroup.svelte';
  import RemoveProjectDialog from './RemoveProjectDialog.svelte';
  import RemoveTaskDialog from './RemoveTaskDialog.svelte';
  import RenameTaskDialog from './RenameTaskDialog.svelte';

  const t = getTranslate();
  const workspace = getWorkspace();
  let query = $state('');
  const searching = $derived(query.trim() !== '');
  /** タスクを折りたたんでいるプロジェクト。shortcut: アプリを開き直すと全部開く。覚えてほしくなったら、一覧と一緒に保存する */
  let folded = $state.raw<number[]>([]);
  /** 新しいタスクを足す先 */
  const current = $derived(workspace.board.projects.find((p) => p.id === workspace.project));
  // 探している間は、折りたたんでいても見つかったタスクを見せる
  const groups = $derived(filterProjects(workspace.board, query).map((g) => ({ ...g, open: searching || !folded.includes(g.project.id) })));
  const unfold = (project: number) => (folded = folded.filter((id) => id !== project));

  let list: HTMLDivElement;
  const reorder = new Reorder(
    'y',
    () => groups.map((g) => g.project.id),
    () => list.children,
    (project, index) => void workspace.moveProject(project, index),
  );

  // 足したものが、検索や折りたたみで隠れないように
  function addProject() {
    query = '';
    void workspace.addProject();
  }
  function reveal(project: number) {
    query = '';
    unfold(project);
  }

  let dialog = $state.raw<SidebarDialog | null>(null);
  const onClose = () => (dialog = null);
</script>

<nav aria-label={t('sidebar-label')}>
  <div class="title-row title" data-tauri-drag-region>
    <h1 data-tauri-drag-region>{t('app-name')}</h1>
  </div>
  {#if workspace.board.projects.length}
    <div class="tools">
      <SearchField label={t('sidebar-search')} bind:value={query} />
      <IconButton icon="folder-plus" size={16} label={t('project-add-hint')} disabled={workspace.adding} onclick={addProject} />
      <IconButton
        icon="compose"
        size={16}
        label={current ? t('task-new', { project: current.name }) : t('task-new-nowhere')}
        disabled={!current}
        onclick={() => current && (dialog = { kind: 'new-task', project: current })}
      />
    </div>
  {/if}
  <div class="projects" bind:this={list}>
    {#each groups as { project, tasks, open } (project.id)}
      <ProjectGroup {project} {tasks} {open} {searching} {reorder} onToggle={() => (open ? (folded = [...folded, project.id]) : unfold(project.id))} onDialog={(d) => (dialog = d)} />
    {:else}
      {#if workspace.board.projects.length}
        <p>{t('sidebar-search-none')}</p>
      {:else}
        <!-- プロジェクトが 1 つもないときは、追加のボタンだけを出す -->
        <Button icon="folder-plus" size="wide" label={t('project-add')} data-tooltip={t('project-add-hint')} disabled={workspace.adding} onclick={addProject} />
      {/if}
    {/each}
  </div>
</nav>
{#if dialog?.kind === 'new-task'}<NewTaskDialog project={dialog.project} onCreate={reveal} {onClose} />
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
