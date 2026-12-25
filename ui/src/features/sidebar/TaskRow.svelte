<script lang="ts">
  import { clock, elapsed } from '../../app/clock.ts';
  import { getTranslate, getWorkspace } from '../../app/context.ts';
  import { listed } from '../../app/listed.ts';
  import { stateLabel } from '../../app/state-label.ts';
  import { statusLabel } from '../../app/status-label.ts';
  import Badge from '../../components/Badge.svelte';
  import Icon from '../../components/Icon.svelte';
  import IconButton from '../../components/IconButton.svelte';
  import NameInput from '../../components/NameInput.svelte';
  import StatusMark from '../../components/StatusMark.svelte';
  import type { Row } from '../../domain/sections.ts';
  import type { CardItem } from '../../domain/workspace.ts';
  import AgentRows from './AgentRows.svelte';
  import type { Live } from './live.svelte.ts';
  import type { RowActs } from './row-acts.ts';

  /** タスク 1 つ。placed は、プロジェクトの段の外に出しているので、どのプロジェクトのものかも見せる。 */
  let { row, placed, live, acts }: { row: Row; placed: boolean; live: Live; acts: RowActs } = $props();
  const t = getTranslate();
  const workspace = getWorkspace();
  const view = $derived(workspace.view.now);
  const task = $derived(row.task);
  const status = $derived(live.statusOf([task.id, ...row.hidden]));
  const current = $derived(workspace.task === task.id);
  const away = $derived(task.archived !== null || task.snoozed !== null);
  const tabindex = $derived(acts.isStop(task) ? 0 : -1);
  const shows = (item: CardItem) => !view.compact && view.items.includes(item);

  /** 名前の下の補足。無いものは出さない */
  const project = $derived(placed ? workspace.board.projects.find(({ id }) => id === task.project)?.name : null);
  const until = $derived(task.archived !== null || task.snoozed === null ? null : task.snoozed ? t('task-snoozed-until', { time: clock(task.snoozed) }) : t('task-snoozed-open'));
  /** 一覧から除いたものは、止まっているとは限らない */
  const programs = $derived(away ? live.programsOf([task.id]) : []);
  /** 状態でまとめていれば、見出しで分かる */
  const state = $derived(shows('state') && (view.group !== 'state' || task.pinned || away) ? task.state : '');
  const note = $derived(shows('note') ? task.note.trim().split('\n')[0] : '');
  const time = $derived(shows('time') ? (elapsed(task.active, live.now) ?? t('time-now')) : null);
  const branch = $derived(shows('branch') ? live.branchOf(task.id) : undefined);
  const ports = $derived(shows('ports') ? live.portsOf(task.id) : []);
  const cards = $derived(shows('plugins') ? live.cardsOf(task.id) : []);
</script>

<!-- 分けたタスクは、親より右に下げる。深いものは、そこで止める（名前が読めなくなる） -->
<li class={acts.marksOf(task.id)} data-spot={task.id} style:margin-inline-start="{Math.min(row.depth, 4) * 12}px">
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div class={['card', { current, away, chosen: acts.isChosen(task), compact: view.compact }]} data-task={task.id} onpointerdown={(event) => acts.press(event, task)} onclickcapture={acts.swallow}>
    {#if acts.renaming() === task.id}
      <div class="task"><NameInput label={t('task-title')} value={task.title} placeholder={t('task-title-example')} onDone={(title) => acts.renamed(task, title)} /></div>
    {:else}
      <button class={['task', { new: live.isNew(task) }]} {tabindex} aria-current={current} onclick={(event) => acts.pick(event, task)} ondblclick={(event) => event.metaKey || event.shiftKey || acts.rename(task)}>{#if status}<span class="status"><StatusMark {status} label={statusLabel(t, status)} /></span>{:else if task.unread}<span class="status"><span class="dot" role="img" aria-label={t('task-unread-mark')} data-tooltip={t('task-unread-mark')}></span></span>{/if}{task.title}</button>
      <span class="tool">
        {#if away}<IconButton icon="undo" {tabindex} label={t('task-restore-named', { task: task.title })} onclick={(event) => acts.restore(event, task)} />
        {:else}<IconButton icon="archive" {tabindex} label={t('task-archive-named', { task: task.title })} onclick={(event) => acts.archive(event, task)} />{/if}
      </span>
    {/if}
    {#if state || cards.length || project || until || programs.length || note || time || branch || ports.length || task.muted}
      <p>
        {#if state}<Badge text={stateLabel(t, state)} />{/if}
        {#each cards as { text, detail, tone, url }, i (i)}
          <!-- 開くものが無ければ、カードを押したのと同じ -->
          <button type="button" tabindex={url ? tabindex : -1} data-tooltip={detail || undefined} onclick={(event) => (url ? acts.openPage(task, url) : acts.pick(event, task))}><Badge {text} {tone} /></button>
        {/each}
        {#if project}<span>{project}</span>{/if}
        {#if until}<span class="whole">{until}</span>{/if}
        {#if programs.length}<span>{t('task-running', { programs: listed(programs) })}</span>{/if}
        {#if note}<span class="note">{note}</span>{/if}
        {#if branch}<span class="branch"><Icon name="branch" size={11} />{branch}</span>{/if}
        {#each ports as { pid, port, program } (`${pid} ${port}`)}<button type="button" {tabindex} aria-label={t('port-open', { port })} data-tooltip={program} onclick={() => acts.openPort(task, port)}>:{port}</button>{/each}
        {#if time}<span class="whole">{time}</span>{/if}
        {#if task.muted}<span class="muted" role="img" aria-label={t('task-muted-mark')}><Icon name="bell-off" size={12} /></span>{/if}
      </p>
    {/if}
    {#if shows('agents') && !away}<div class="inside"><AgentRows {task} {live} {tabindex} onShow={(agent) => acts.show(agent)} /></div>{/if}
    {#if row.children}
      <button type="button" class="children" {tabindex} aria-expanded={!row.folded} onclick={() => acts.fold(row)}>
        <span class={{ folded: row.folded }}><Icon name="chevron-down" size={12} /></span>{t('task-children', { count: row.children })}
      </button>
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

  .card.chosen {
    border-color: var(--focus);
    background: color-mix(in srgb, var(--focus) 12%, var(--raised));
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

  .compact .task {
    padding-block: var(--space-1);
  }

  .new {
    color: var(--fg);
    font-weight: 600;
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

  .compact .status {
    inset-block-start: var(--space-1);
  }

  .compact p {
    margin-block-start: -4px;
  }

  .compact .tool {
    inset-block-start: 1px;
  }

  .dot {
    display: block;
    width: 7px;
    height: 7px;
    margin-inline-start: 3px;
    border-radius: 50%;
    background: var(--focus);
  }

  p {
    display: flex;
    flex-wrap: wrap;
    gap: 2px var(--space-2);
    align-items: center;
    margin: -6px 0 0;
    padding: 0 10px 6px 27px;
    color: var(--muted);
    font-size: var(--text-s);
    line-height: 1.5;
  }

  p span {
    overflow: hidden;
    max-width: 100%;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  /* 残りの幅に入らなければ、次の行に送る */
  p .note {
    flex: 1 1 50%;
  }

  p .branch {
    display: inline-flex;
    gap: 3px;
    align-items: center;
  }

  /* カード全体を押せるようにしているものより、前に出す */
  p button,
  .children {
    position: relative;
    border-radius: var(--radius-s);
    color: inherit;
    font-size: inherit;
  }

  p button:hover,
  .children:hover {
    color: var(--fg);
  }

  .inside {
    margin-block-start: -4px;
    padding: 0 4px 4px 21px;
  }

  .children {
    display: flex;
    gap: 3px;
    align-items: center;
    margin-block-start: -2px;
    padding: 0 6px 6px 11px;
    color: var(--muted);
    font-size: var(--text-s);
    line-height: 1.5;
  }

  .children span {
    display: grid;
    transition: rotate 150ms;
  }

  .children .folded {
    rotate: -90deg;
  }

  p .whole,
  p .muted {
    flex: none;
  }

  .muted {
    display: grid;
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
