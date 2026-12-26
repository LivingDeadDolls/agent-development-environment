<script lang="ts">
  import { onMount } from 'svelte';
  import { getTranslate, getWorkspace } from '../../app/context.ts';
  import { statusLabel } from '../../app/status-label.ts';
  import IconButton from '../../components/IconButton.svelte';
  import Menu from '../../components/Menu.svelte';
  import ProjectImage from '../../components/ProjectImage.svelte';
  import type { Reorder } from '../../components/reorder.svelte.ts';
  import StatusMark from '../../components/StatusMark.svelte';
  import { mostUrgent, type Status } from '../../domain/layout.ts';
  import type { Project, Task } from '../../domain/workspace.ts';
  import type { SidebarDialog } from './dialog.ts';
  import TaskRow from './TaskRow.svelte';

  /** プロジェクトの行と、その下のタスク。 */
  interface Props {
    project: Project;
    tasks: Task[];
    open: boolean;
    /** 絞り込んでいる間は、折りたたみも並べ替えもできない */
    searching: boolean;
    reorder: Reorder;
    statuses: ReadonlyMap<number, Status>;
    onToggle: () => void;
    onDialog: (dialog: SidebarDialog) => void;
  }
  let { project, tasks, open, searching, reorder, statuses, onToggle, onDialog }: Props = $props();
  const t = getTranslate();
  const workspace = getWorkspace();
  /** 折りたたむとタスクの印が見えないので、まとめて出す */
  const hidden = $derived(open ? null : mostUrgent(tasks.map(({ id }) => statuses.get(id))));
  onMount(() => void workspace.loadImage(project.id));
</script>

<section class={[{ current: workspace.project === project.id }, reorder.classes(project.id)]}>
  <div class="project">
    <h2
      onpointerdown={(event) => !searching && reorder.press(event, project.id)}
      onclickcapture={reorder.swallow}
    >
      <button aria-current={workspace.project === project.id && workspace.task === null} data-tooltip={project.path} onclick={() => (workspace.project = project.id)}>
        <ProjectImage src={workspace.images[project.id]} name={project.name} /><span class="name">{project.name}</span>{#if hidden}<StatusMark status={hidden} label={statusLabel(t, hidden)} />{/if}
      </button>
    </h2>
    <span class={['fold', { open }]}>
      <IconButton
        icon="chevron-down"
        label={open ? t('project-fold', { project: project.name }) : t('project-unfold', { project: project.name })}
        aria-expanded={open}
        disabled={searching}
        onclick={onToggle}
      />
    </span>
    <Menu label={t('project-menu', { project: project.name })} items={[{ label: t('project-remove'), onclick: () => onDialog({ kind: 'remove-project', project }) }]} />
  </div>
  <ul hidden={!open}>
    {#each tasks as task (task.id)}
      <TaskRow {task} status={statuses.get(task.id) ?? null} {onDialog} />
    {/each}
  </ul>
</section>

<style>
  /* 中のすき間は、タスクの側（TaskRow）だけが持つ。タスクが無いときに開いても閉じても、高さが変わらないように */
  section {
    position: relative;
    margin-block-end: var(--space-2);
    border-radius: var(--radius-l);
  }

  .current {
    background: color-mix(in srgb, var(--raised) 50%, transparent);
  }

  .project {
    display: flex;
    align-items: center;
    padding: var(--space-1);
    border-radius: inherit;
  }

  section:not(.current) .project:hover {
    background: color-mix(in srgb, var(--raised) 40%, transparent);
  }

  .dragged {
    opacity: 0.4;
  }

  /* ドラッグしたプロジェクトが入る場所 */
  .before::before,
  .after::after {
    position: absolute;
    inset-inline: 0;
    height: 2px;
    background: var(--accent);
    content: '';
  }

  .before::before {
    top: calc(-1 * var(--space-1));
  }

  .after::after {
    bottom: calc(-1 * var(--space-1));
  }

  h2 {
    flex: 1;
    min-width: 0;
    margin: 0;
    font-size: var(--text-m);
    font-weight: 600;
  }

  h2 button {
    display: flex;
    align-items: center;
    width: 100%;
    color: var(--muted);
    text-align: start;
  }

  h2 button[aria-current='true'] {
    color: var(--fg);
  }

  .name {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .name + :global([role='img']) {
    margin-inline-start: 6px;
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
    margin: 0;
    padding: 0 var(--space-1);
    list-style: none;
  }
</style>
