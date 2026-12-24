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
  import { stateLabel } from '../../app/state-label.ts';
  import type { MenuItem } from '../../components/MenuList.svelte';
  import { ALL, ARCHIVED, PINNED, SNOOZED, type Section } from '../../domain/sections.ts';
  import type { Project } from '../../domain/workspace.ts';
  import { toMessage } from '../../app/to-message.ts';
  import type { SidebarDialog } from './dialog.ts';
  import type { RowActs } from './row-acts.ts';
  import TaskRow from './TaskRow.svelte';

  /** 段の見出しと、その下のタスク。 */
  interface Props {
    section: Section;
    /** 見出しの、ドラッグの行き先としての番号 */
    spot: number;
    /** 絞り込んでいる間は、折りたたみも並べ替えもできない */
    searching: boolean;
    /** プロジェクトの並べ替え */
    projects: Reorder;
    acts: RowActs;
    onToggle: () => void;
    onDialog: (dialog: SidebarDialog) => void;
  }
  let { section, spot, searching, projects, acts, onToggle, onDialog }: Props = $props();
  const t = getTranslate();
  const workspace = getWorkspace();
  const { view } = workspace;
  const project = $derived(section.project);
  const open = $derived(section.open);
  const own = $derived(({ [PINNED]: { name: t('sidebar-pinned'), icon: 'pin' }, [SNOOZED]: { name: t('sidebar-snoozed'), icon: 'clock' }, [ARCHIVED]: { name: t('sidebar-archived'), icon: 'archive' }, [ALL]: { name: t('sidebar-all'), icon: 'terminal' } } as const)[section.key]);
  /** 状態の段か、グループの見出し */
  const [kind, label] = $derived(own || project ? [] : [section.key.slice(0, section.key.indexOf(':')), section.key.slice(section.key.indexOf(':') + 1)]);
  const name = $derived(project?.name ?? own?.name ?? (kind === 'group' ? label! : label ? stateLabel(t, label) : t('sidebar-no-state')));
  const chosen = $derived(!!project && workspace.project === project.id);
  /** 折りたたむとタスクの印が見えないので、まとめて出す */
  const hidden = $derived(open ? null : acts.statusOf(section.tasks.map(({ id }) => id)));

  /** 片付けたものは増え続けるので、一度に出す数を限る */
  const STEP = 20;
  let limit = $state(STEP);
  const shown = $derived(section.key === ARCHIVED ? section.rows.slice(0, limit) : section.rows);
  const left = $derived(section.rows.length - shown.length);

  const groups = $derived([...new Set(workspace.board.projects.map(({ group }) => group).filter(Boolean))]);
  const join = (projects: Project[], group: string) => void (async () => {
      for (const { id } of projects) await workspace.groupProject(id, group);
    })().catch((e) => (workspace.error = toMessage(e)));
  const inside = $derived(kind === 'group' ? workspace.board.projects.filter(({ group }) => group === label) : []);
  const items = $derived<MenuItem[]>(
    project
      ? [
          {
            label: t('project-group'),
            submenu: [
              ...groups.map((group) => ({ label: group, selected: group === project.group, onclick: () => join([project], group) })),
              { label: t('project-group-new'), lined: groups.length > 0, onclick: () => onDialog({ kind: 'group', projects: [{ ...project, group: '' }] }) },
              ...(project.group ? [{ label: t('project-group-leave'), onclick: () => join([project], '') }] : []),
            ],
          },
          { label: t('project-hide'), onclick: () => view.change({ hiddenProjects: [...view.now.hiddenProjects, project.id] }) },
          { label: t('project-remove'), lined: true, onclick: () => onDialog({ kind: 'remove-project', project }) },
        ]
      : [
          { label: t('project-group-rename'), onclick: () => onDialog({ kind: 'group', projects: inside }) },
          { label: t('project-group-dissolve'), onclick: () => join(inside, '') },
        ],
  );
  onMount(() => void (project && workspace.loadImage(project.id)));
</script>

<section class={[{ current: chosen, grouped: section.grouped }, project && projects.classes(project.id)]} data-project={project?.id}>
  <div class={['head', { into: acts.marksOf(spot).after }]} data-spot={spot}>
    {#if project}
      <h2 onpointerdown={(event) => !searching && projects.press(event, project.id)} onclickcapture={projects.swallow}>
        <button aria-current={chosen && workspace.task === null} data-tooltip={project.path} onclick={() => (workspace.project = project.id)}>
          <ProjectImage src={workspace.images[project.id]} name={project.name} /><span class="name">{project.name}</span>{#if hidden}<StatusMark status={hidden} label={statusLabel(t, hidden)} />{/if}
        </button>
      </h2>
      <span class={['fold', { open }]}>
        <IconButton icon="chevron-down" label={open ? t('project-fold', { project: name }) : t('project-unfold', { project: name })} aria-expanded={open} disabled={searching} onclick={onToggle} />
      </span>
      <Menu label={t('project-menu', { project: name })} {items} />
    {:else}
      <h2>
        <button aria-expanded={open} disabled={searching} onclick={onToggle}>
          <span class="icon"><Icon name={own?.icon ?? (kind === 'group' ? 'folder' : 'circle-check')} size={14} /></span><span class="name">{name}</span>{#if !open}<span class="count">{section.tasks.length}</span>{/if}{#if hidden}<StatusMark status={hidden} label={statusLabel(t, hidden)} />{/if}
          <span class={['fold', { open, beside: kind === 'group' }]}><Icon name="chevron-down" size={14} /></span>
        </button>
      </h2>
      {#if kind === 'group'}<Menu label={t('project-menu', { project: name })} {items} />{/if}
    {/if}
  </div>
  {#if open && !section.heading}
    <ul>
      {#each shown as row (row.task.id)}
        <TaskRow {row} placed={!project} {acts} />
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

  /* グループの中のプロジェクトは、見出しより右に下げる */
  .grouped {
    margin-inline-start: var(--space-3);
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

  h2 .beside {
    margin-inline-end: 5px;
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
