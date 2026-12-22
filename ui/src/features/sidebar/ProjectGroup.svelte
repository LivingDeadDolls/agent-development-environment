<script lang="ts">
  import { getTranslate } from '../../app/context.ts';
  import IconButton from '../../components/IconButton.svelte';
  import Menu from '../../components/Menu.svelte';
  import type { Project, Task } from '../../domain/workspace.ts';
  import type { SidebarDialog } from './dialog.ts';
  import ProjectImage from './ProjectImage.svelte';
  import TaskRow from './TaskRow.svelte';

  /** プロジェクトの行と、その下のタスク。 */
  interface Props {
    project: Project;
    tasks: Task[];
    open: boolean;
    /** 折りたためるか */
    foldable: boolean;
    onToggle: () => void;
    onDialog: (dialog: SidebarDialog) => void;
  }
  let { project, tasks, open, foldable, onToggle, onDialog }: Props = $props();
  const t = getTranslate();
</script>

<div class="project">
  <ProjectImage {project} />
  <h2 title={project.path}>{project.name}</h2>
  <span class={['fold', { open }]}>
    <IconButton
      icon="chevron-down"
      label={open ? t('project-fold', { project: project.name }) : t('project-unfold', { project: project.name })}
      aria-expanded={open}
      disabled={!foldable}
      onclick={onToggle}
    />
  </span>
  <Menu label={t('project-menu', { project: project.name })} items={[{ label: t('project-remove'), onclick: () => onDialog({ kind: 'remove-project', project }) }]} />
  <IconButton icon="compose" label={t('task-new', { project: project.name })} onclick={() => onDialog({ kind: 'new-task', project })} />
</div>
<ul hidden={!open}>
  {#each tasks as task (task.id)}
    <TaskRow {task} {onDialog} />
  {/each}
</ul>

<style>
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
</style>
