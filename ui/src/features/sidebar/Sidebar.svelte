<script lang="ts">
  import { getTranslate, getWorkspace } from '../../app/context.ts';
  import Button from '../../components/Button.svelte';
  import IconButton from '../../components/IconButton.svelte';
  import Menu from '../../components/Menu.svelte';
  import SearchField from '../../components/SearchField.svelte';
  import { filterProjects } from '../../domain/project-filter.ts';
  import type { Project, Task } from '../../domain/workspace.ts';
  import NewTaskDialog from './NewTaskDialog.svelte';
  import ProjectImage from './ProjectImage.svelte';
  import RemoveProjectDialog from './RemoveProjectDialog.svelte';
  import RemoveTaskDialog from './RemoveTaskDialog.svelte';
  import RenameTaskDialog from './RenameTaskDialog.svelte';

  const t = getTranslate();
  const workspace = getWorkspace();
  let query = $state('');
  const searching = $derived(query.trim() !== '');
  /** タスクを折りたたんでいるプロジェクト。shortcut: アプリを開き直すと全部開く。覚えてほしくなったら、一覧と一緒に保存する */
  let folded = $state.raw<number[]>([]);
  // 探している間は、折りたたんでいても見つかったタスクを見せる
  const groups = $derived(filterProjects(workspace.board, query).map((g) => ({ ...g, open: searching || !folded.includes(g.project.id) })));
  const unfold = (project: number) => (folded = folded.filter((id) => id !== project));

  // 足したものが、検索や折りたたみで隠れないように
  function addProject() {
    query = '';
    void workspace.addProject();
  }
  function reveal(project: number) {
    query = '';
    unfold(project);
  }

  /** 開いているダイアログと、その相手 */
  let dialog = $state.raw<{ kind: 'new-task' | 'remove-project'; project: Project } | { kind: 'rename-task' | 'remove-task'; task: Task } | null>(null);
  const onClose = () => (dialog = null);
</script>

<nav aria-label={t('sidebar-label')}>
  <div class="title-row title" data-tauri-drag-region>
    <h1 data-tauri-drag-region>{t('app-name')}</h1>
  </div>
  {#if workspace.board.projects.length}
    <div class="tools">
      <SearchField label={t('sidebar-search')} bind:value={query} />
      <IconButton icon="folder-plus" size={16} label={t('project-add')} hint={t('project-add-hint')} disabled={workspace.adding} onclick={addProject} />
    </div>
  {/if}
  <div class="projects">
    {#each groups as { project, tasks, open } (project.id)}
      <div class="project">
        <ProjectImage {project} />
        <h2 title={project.path}>{project.name}</h2>
        <span class={['fold', { open }]}>
          <IconButton
            icon="chevron-down"
            label={open ? t('project-fold', { project: project.name }) : t('project-unfold', { project: project.name })}
            aria-expanded={open}
            disabled={searching}
            onclick={() => (open ? (folded = [...folded, project.id]) : unfold(project.id))}
          />
        </span>
        <Menu label={t('project-menu', { project: project.name })} items={[{ label: t('project-remove'), onclick: () => (dialog = { kind: 'remove-project', project }) }]} />
        <IconButton icon="compose" label={t('task-new', { project: project.name })} onclick={() => (dialog = { kind: 'new-task', project })} />
      </div>
      <ul hidden={!open}>
        {#each tasks as task (task.id)}
          <li>
            <button class="task" title={task.title} aria-current={workspace.task === task.id} onclick={() => (workspace.task = task.id)}>{task.title}</button>
            <span class="more">
              <Menu
                label={t('task-menu', { task: task.title })}
                items={[
                  { label: t('task-rename'), onclick: () => (dialog = { kind: 'rename-task', task }) },
                  { label: t('task-remove'), onclick: () => (dialog = { kind: 'remove-task', task }) },
                ]}
              />
            </span>
          </li>
        {/each}
      </ul>
    {:else}
      {#if workspace.board.projects.length}
        <p>{t('sidebar-search-none')}</p>
      {:else}
        <!-- プロジェクトが 1 つもないときは、追加のボタンだけを出す -->
        <Button icon="folder-plus" size="wide" label={t('project-add')} title={t('project-add-hint')} disabled={workspace.adding} onclick={addProject} />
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

  .project {
    display: flex;
    align-items: center;
    margin: var(--space-3) 0 var(--space-1);
    padding: 2px var(--space-1);
  }

  .project:first-child {
    margin-block-start: var(--space-2);
  }

  h2 {
    flex: 1;
    overflow: hidden;
    margin: 0;
    color: var(--muted);
    font-size: var(--text-m);
    font-weight: 600;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .fold {
    transition: rotate 150ms;
  }

  .fold:not(.open) {
    rotate: -90deg;
  }

  ul[hidden] {
    display: none;
  }

  ul {
    display: flow-root;
    margin: 0;
    padding: 0 0 0 var(--space-5);
    list-style: none;
  }

  li {
    position: relative;
    margin-block-end: var(--space-1);
  }

  /* 行に乗せたときと、キーボードで来たときだけ見せる（メニューを開いている間も、フォーカスが中にある） */
  .more {
    opacity: 0;
  }

  li:hover .more,
  .more:focus-within {
    opacity: 1;
  }

  li .more {
    position: absolute;
    inset: 0 var(--space-1) 0 auto;
    display: grid;
    align-items: center;
  }

  .task {
    display: block;
    overflow: hidden;
    width: 100%;
    padding: var(--space-2) 30px var(--space-2) 10px;
    border: 1px solid transparent;
    border-radius: var(--radius-l);
    background: color-mix(in srgb, var(--raised) 35%, transparent);
    color: color-mix(in srgb, var(--fg) 80%, transparent);
    font-size: var(--text-l);
    line-height: 1.375;
    text-align: start;
    text-overflow: ellipsis;
    white-space: nowrap;
    transition:
      background-color 150ms,
      color 150ms;
  }

  li:hover .task {
    background: color-mix(in srgb, var(--raised) 70%, transparent);
    color: var(--fg);
  }

  .task[aria-current='true'] {
    border-color: var(--line);
    background: var(--raised);
    color: var(--fg);
  }
</style>
