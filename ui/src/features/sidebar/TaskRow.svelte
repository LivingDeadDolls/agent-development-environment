<script lang="ts">
  import { getTranslate, getWorkspace } from '../../app/context.ts';
  import { listed } from '../../app/listed.ts';
  import { statusLabel } from '../../app/status-label.ts';
  import IconButton from '../../components/IconButton.svelte';
  import NameInput from '../../components/NameInput.svelte';
  import ProjectImage from '../../components/ProjectImage.svelte';
  import StatusMark from '../../components/StatusMark.svelte';
  import type { Task } from '../../domain/workspace.ts';
  import type { RowActs } from './row-acts.ts';

  /** タスク 1 つ。placed は、プロジェクトの段の外に出しているので、どのプロジェクトのものかも見せる。 */
  let { task, placed, acts }: { task: Task; placed: boolean; acts: RowActs } = $props();
  const t = getTranslate();
  const workspace = getWorkspace();
  const status = $derived(acts.statusOf([task.id]));
  const current = $derived(workspace.task === task.id);
  const project = $derived(placed ? workspace.board.projects.find(({ id }) => id === task.project) : undefined);
  const pinned = $derived(!!project && task.archived === null);
  /** 片付けたものは、止まっているとは限らない */
  const programs = $derived(task.archived === null ? [] : acts.programsOf([task.id]));
</script>

<li class={acts.marksOf(task.id)} data-spot={task.id}>
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div class={['card', { current, pinned, away: task.archived !== null }]} data-task={task.id} onpointerdown={(event) => acts.press(event, task)} onclickcapture={acts.swallow}>
    {#if project && pinned}<span class="project"><ProjectImage src={workspace.images[project.id]} name={project.name} /></span>{/if}
    {#if acts.renaming() === task.id}
      <div class="task"><NameInput label={t('task-title')} value={task.title} onDone={(title) => acts.renamed(task, title)} /></div>
    {:else}
      <button class="task" tabindex={acts.isStop(task) ? 0 : -1} data-tooltip={task.title} aria-current={current} onclick={() => acts.pick(task)} ondblclick={() => acts.rename(task)}>{#if status}<span class="status"><StatusMark {status} label={statusLabel(t, status)} /></span>{/if}{task.title}</button>
      <span class="tool">
        {#if task.archived === null}<IconButton icon="archive" label={t('task-archive-named', { task: task.title })} onclick={(event) => acts.archive(event, task)} />
        {:else}<IconButton icon="undo" label={t('task-restore-named', { task: task.title })} onclick={(event) => acts.restore(event, task)} />{/if}
      </span>
    {/if}
    {#if project || programs.length}
      <p>
        {#if project}<span>{project.name}</span>{/if}
        {#if programs.length}<span>{t('task-running', { programs: listed(programs) })}</span>{/if}
      </p>
    {/if}
  </div>
</li>

<style>
  li {
    position: relative;
    padding-block-end: var(--space-1);
  }

  .dragged {
    opacity: 0.4;
  }

  /* ドラッグしたものが入る場所 */
  .before::before,
  .after::after {
    position: absolute;
    inset-inline: 0;
    height: 2px;
    background: var(--accent);
    content: '';
  }

  .before::before {
    top: -3px;
  }

  .after::after {
    bottom: 1px;
  }

  .card {
    position: relative;
    border: 1px solid transparent;
    border-radius: var(--radius-l);
    background: color-mix(in srgb, var(--raised) 35%, transparent);
    color: color-mix(in srgb, var(--fg) 80%, transparent);
    transition:
      background-color 150ms,
      color 150ms;
  }

  li:hover .card {
    background: color-mix(in srgb, var(--raised) 70%, transparent);
    color: var(--fg);
  }

  .away {
    color: var(--muted);
  }

  .card.current {
    border-color: var(--line);
    background: var(--raised);
    color: var(--fg);
  }

  .task {
    display: block;
    box-sizing: border-box;
    overflow: hidden;
    width: 100%;
    /* 左は、プロジェクトの名前と同じ位置から（画像 20px とすき間 8px。枠線の 1px を引く） */
    padding: var(--space-2) 10px var(--space-2) 27px;
    font-size: var(--text-l);
    line-height: 1.375;
    text-align: start;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  /* 下の補足も含めて、カードのどこを押しても開く */
  button.task::after {
    position: absolute;
    inset: 0;
    border-radius: inherit;
    content: '';
  }

  .task:focus-visible {
    outline: none;
  }

  .task:focus-visible::after {
    outline: 1px solid var(--focus);
  }

  /* 名前の位置をずらさないように、左の余白に出す */
  .status {
    position: absolute;
    inset-block-start: var(--space-2);
    inset-inline-start: 7px;
    display: grid;
    align-items: center;
    height: 1lh;
  }

  p {
    display: flex;
    gap: var(--space-2);
    margin: -6px 0 0;
    padding: 0 10px 6px 27px;
    color: var(--muted);
    font-size: var(--text-s);
    line-height: 1.5;
  }

  /* 状態の印と、名前の間 */
  .project {
    position: absolute;
    inset-block-start: var(--space-2);
    inset-inline-start: 27px;
    display: grid;
    align-items: center;
    height: 1lh;
    font-size: var(--text-l);
    line-height: 1.375;
  }

  /* 画像 20px とすき間 8px の分 */
  .pinned .task,
  .pinned p {
    padding-inline-start: 55px;
  }

  p span {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  /* 右の端に、乗せたときだけ出す。名前とは重ねない */
  .tool {
    position: absolute;
    inset-block-start: 5px;
    inset-inline-end: 5px;
    opacity: 0;
  }

  li:hover .tool,
  .tool:focus-within {
    opacity: 1;
  }

  li:hover button.task {
    padding-inline-end: 32px;
  }
</style>
