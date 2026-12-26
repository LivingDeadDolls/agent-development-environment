<script lang="ts">
  import { onMount } from 'svelte';
  import { getTranslate, getWorkspace } from '../../app/context.ts';
  import { statusLabel } from '../../app/status-label.ts';
  import Button from '../../components/Button.svelte';
  import Icon from '../../components/Icon.svelte';
  import IconButton from '../../components/IconButton.svelte';
  import Menu from '../../components/Menu.svelte';
  import ProjectImage from '../../components/ProjectImage.svelte';
  import type { Reorder } from '../../components/reorder.svelte.ts';
  import StatusMark from '../../components/StatusMark.svelte';
  import { ARCHIVED, type Section } from '../../domain/sections.ts';
  import type { SidebarDialog } from './dialog.ts';
  import type { RowActs } from './row-acts.ts';
  import TaskRow from './TaskRow.svelte';

  /** 段の見出しと、その下のタスク。 */
  interface Props {
    section: Section;
    open: boolean;
    /** 見出しの、ドラッグの行き先としての番号 */
    spot: number;
    /** 絞り込んでいる間は、折りたたみも並べ替えもできない */
    searching: boolean;
    /** プロジェクトの並べ替え */
    projects: Pick<Reorder, 'press' | 'swallow' | 'classes'>;
    acts: RowActs;
    onToggle: () => void;
    onDialog: (dialog: SidebarDialog) => void;
  }
  let { section, open, spot, searching, projects, acts, onToggle, onDialog }: Props = $props();
  const t = getTranslate();
  const workspace = getWorkspace();
  const project = $derived(section.project);
  const name = $derived(project?.name ?? (section.key === ARCHIVED ? t('sidebar-archived') : t('sidebar-pinned')));
  const chosen = $derived(!!project && workspace.project === project.id);
  /** 開いているのが、中のタスクではなく、プロジェクトのフォルダそのもの */
  const shownHere = $derived(chosen && (workspace.home || workspace.task === null));
  /** プロジェクトのフォルダそのもの。開いたことがあれば、ある */
  const home = $derived(workspace.board.tasks.find((task) => task.home && task.project === project?.id));
  /** 見出しに出す印。折りたたむとタスクの印が見えないので、まとめて出す */
  const status = $derived(acts.statusOf([...(home ? [home] : []), ...(open ? [] : section.tasks)].map(({ id }) => id)));

  /** 片付けたものは増え続けるので、一度に出す数を限る */
  const STEP = 20;
  let limit = $state(STEP);
  const shown = $derived(section.key === ARCHIVED ? section.tasks.slice(0, limit) : section.tasks);
  const left = $derived(section.tasks.length - shown.length);
  onMount(() => void (project && workspace.loadImage(project.id)));
</script>

<section class={[{ current: chosen }, project && projects.classes(project.id)]} data-project={project?.id}>
  <div class={['head', { into: acts.marksOf(spot).after, open: shownHere }]} data-spot={spot}>
    {#if project}
      <h2 onpointerdown={(event) => !searching && projects.press(event, project.id)} onclickcapture={projects.swallow}>
        <button aria-current={shownHere} data-tooltip={project.path} onclick={() => acts.pickProject(project.id)}>
          <ProjectImage src={workspace.images[project.id]} name={project.name} /><span class="name">{project.name}</span>{#if status}<StatusMark {status} label={statusLabel(t, status)} />{/if}
        </button>
      </h2>
      <span class={['fold', { open }]}>
        <IconButton icon="chevron-down" label={open ? t('project-fold', { project: name }) : t('project-unfold', { project: name })} aria-expanded={open} disabled={searching} onclick={onToggle} />
      </span>
      <Menu label={t('project-menu', { project: name })} items={[{ label: t('project-remove'), onclick: () => onDialog({ kind: 'remove-project', project }) }]} />
    {:else}
      <h2>
        <button aria-expanded={open} disabled={searching} onclick={onToggle}>
          <span class="icon"><Icon name={section.key === ARCHIVED ? 'archive' : 'pin'} size={14} /></span><span class="name">{name}</span>{#if !open}<span class="count">{section.tasks.length}</span>{/if}{#if status}<StatusMark {status} label={statusLabel(t, status)} />{/if}
          <span class={['fold', { open }]}><Icon name="chevron-down" size={14} /></span>
        </button>
      </h2>
    {/if}
  </div>
  {#if open}
    <ul>
      {#each shown as task (task.id)}
        <TaskRow {task} placed={!project} {acts} />
      {/each}
    </ul>
    {#if left > 0}<Button size="wide" label={t('sidebar-more', { count: Math.min(left, STEP) })} onclick={() => (limit += STEP)} />{/if}
  {/if}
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

  .head {
    position: relative;
    display: flex;
    align-items: center;
    padding: var(--space-1);
    border-radius: inherit;
  }

  .head.open {
    outline: 1px solid var(--line);
    outline-offset: -1px;
    background: var(--raised);
  }

  section:not(.current) .head:hover {
    background: color-mix(in srgb, var(--raised) 40%, transparent);
  }

  .dragged {
    opacity: 0.4;
  }

  /* ドラッグしたプロジェクトが入る場所 */
  .before::before,
  .after::after,
  .into::after {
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

  /* ドラッグしたタスクが、この段に入る */
  .into::after {
    bottom: -1px;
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

  /* 探している間は、いつも開いている */
  h2 button:disabled {
    opacity: 1;
  }

  .name {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  /* プロジェクトの画像と同じ幅 */
  .icon {
    display: grid;
    flex: none;
    place-items: center;
    width: 20px;
    height: 24px;
    margin-inline-end: var(--space-2);
  }

  .count {
    margin-inline-start: 6px;
    font-weight: 400;
  }

  h2 :global([role='img']) {
    margin-inline-start: 6px;
  }

  .fold {
    transition: rotate 150ms;
  }

  /* 上のプロジェクトのもの（IconButton）と、縦にそろえる */
  h2 .fold {
    display: grid;
    margin-inline: auto 29px;
  }

  .fold:not(.open) {
    rotate: -90deg;
  }

  ul {
    margin: 0;
    padding: 0 var(--space-1);
    list-style: none;
  }
</style>
