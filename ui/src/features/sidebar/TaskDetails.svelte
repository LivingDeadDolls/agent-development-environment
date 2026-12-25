<script lang="ts">
  import { tick } from 'svelte';
  import { clock } from '../../app/clock.ts';
  import { getHost, getPages, getTranslate, getWorkspace } from '../../app/context.ts';
  import { stateLabel } from '../../app/state-label.ts';
  import Button from '../../components/Button.svelte';
  import IconButton from '../../components/IconButton.svelte';
  import Markdown from '../../components/Markdown.svelte';
  import type { Port } from '../../domain/workspace.ts';
  import AgentRows from './AgentRows.svelte';
  import type { SidebarDialog } from './dialog.ts';
  import type { Live } from './live.svelte.ts';
  import type { RowActs } from './row-acts.ts';

  /**
   * カードにマウスを乗せたときに、横に出す詳しい中身（名前とメモの全部、作業フォルダ、ブランチ、ポート）。中も押せる。
   * open で開くと、キーボードが中に移る（Escape で戻る）。
   */
  let { live, acts, onDialog }: { live: Live; acts: RowActs; onDialog: (dialog: SidebarDialog) => void } = $props();
  const t = getTranslate();
  const host = getHost();
  const pages = getPages();
  const workspace = getWorkspace();
  /** 乗せてから出すまで（ミリ秒） */
  const DELAY = 600;
  /** カードから中へ、斜めに動かす間に消えないように */
  const STAY = 250;

  let card = $state<HTMLDivElement>();
  let at = $state.raw<{ id: number; x: number; y: number; row: HTMLElement } | null>(null);
  const task = $derived(at && workspace.board.tasks.find(({ id }) => id === at!.id));
  const project = $derived(workspace.board.projects.find(({ id }) => id === task?.project));
  const folder = $derived(task?.folder ?? project?.path ?? '');
  const parent = $derived(workspace.board.tasks.find(({ id }) => id === task?.parent));
  const branch = $derived(task && live.branchOf(task.id));
  const ports = $derived(task ? live.portsOf(task.id) : []);
  let timer = 0;
  /** 最後にマウスが動いた場所 */
  let spot = '';
  /** 押したカード。一度離れるまで出さない */
  let pressed: number | null = null;
  /** open で開く前に、キーボードのあった所 */
  let before: HTMLElement | null = null;

  const rowOf = (target: EventTarget | null) => (target instanceof Element ? target.closest<HTMLElement>('nav [data-task]') : null);
  const isInside = (target: EventTarget | null) => !!card && target instanceof Node && card.contains(target);
  /** メニューや名前の変更と重ならない */
  const canShow = (row: HTMLElement) => row.isConnected && !row.querySelector('input') && !document.querySelector('[popover="auto"]:popover-open, dialog[open], .dragging');

  function show(row: HTMLElement) {
    at = { id: Number(row.dataset.task), x: row.closest('nav')!.getBoundingClientRect().right, y: row.getBoundingClientRect().top, row };
    live.detailed = true;
    void live.lookSlowly();
  }
  function hide() {
    clearTimeout(timer);
    if (!at) return;
    at = null;
    live.detailed = false;
  }
  export async function open(row: HTMLElement) {
    before = document.activeElement as HTMLElement | null;
    show(row);
    await tick();
    card?.querySelector('button')?.focus();
  }

  function onpointerover({ target, buttons, clientX, clientY }: PointerEvent) {
    // 中身が替わると、WebKit は、止まっているマウスの下に来たものも知らせる
    if (spot === `${clientX},${clientY}` || isInside(document.activeElement)) return;
    clearTimeout(timer);
    const row = rowOf(target);
    const id = Number(row?.dataset.task);
    if (id !== pressed) pressed = null;
    if (isInside(target) || (row && (id === at?.id || id === pressed))) return;
    if (row && !buttons) timer = window.setTimeout(() => canShow(row) && show(row), at ? STAY : DELAY);
    else if (at) timer = window.setTimeout(hide, STAY);
  }
  function onpointerdowncapture({ target }: PointerEvent) {
    if (isInside(target)) return;
    const row = rowOf(target);
    pressed = row && Number(row.dataset.task);
    hide();
  }
  function onkeydowncapture(event: KeyboardEvent) {
    const inside = isInside(document.activeElement);
    if (inside && event.key !== 'Escape') return;
    hide();
    if (!inside) return;
    event.preventDefault();
    event.stopPropagation();
    before?.focus();
  }

  const openPage = (url: string) => task && acts.openPage(task, url);
  const urlOf = ({ port }: Port) => `http://localhost:${port}`;
  /** ダイアログを開くと、ここは閉じる */
  function ask(dialog: SidebarDialog) {
    hide();
    onDialog(dialog);
  }
</script>

<svelte:window
  {onpointerover}
  {onpointerdowncapture}
  {onkeydowncapture}
  onpointermove={({ clientX, clientY }) => (spot = `${clientX},${clientY}`)}
  onpointerout={({ relatedTarget }) => !relatedTarget && at && (timer = window.setTimeout(hide, STAY))}
  onscrollcapture={({ target }) => at && (target as Node).contains(at.row) && hide()}
  onblur={hide}
/>

{#snippet copy(label: string, text: string)}<IconButton icon="copy" {label} onclick={() => host.copy(text)} />{/snippet}

{#if at && task}
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div
    bind:this={card}
    {@attach (element) => element.showPopover()}
    {@attach pages.over}
    popover="manual"
    role="dialog"
    aria-label={task.title}
    tabindex="-1"
    style:--x="{at.x}px"
    style:--y="{at.y}px"
    onmousedown={(event) => event.preventDefault()}
    onfocusout={({ relatedTarget }) => relatedTarget && !isInside(relatedTarget) && hide()}
  >
    <h3>{task.title}</h3>
    <dl>
      {#if project}<dt>{t('task-project')}</dt><dd>{project.name}</dd>{/if}
      {#if task.state}<dt>{t('task-state')}</dt><dd>{stateLabel(t, task.state)}</dd>{/if}
      {#if parent}<dt>{t('task-parent')}</dt><dd>{parent.title}</dd>{/if}
      <dt>{t('task-folder')}</dt><dd class="path">&lrm;{folder}&lrm;</dd>{@render copy(t('task-copy-path'), folder)}
      {#if branch}<dt>{t('view-item-branch')}</dt><dd>{branch}</dd>{@render copy(t('task-copy-branch'), branch)}{/if}
      <dt>{t('view-item-time')}</dt><dd>{clock(task.active)}</dd>
      {#each ports as port (`${port.pid} ${port.port}`)}
        <dt>{t('view-item-ports')}</dt>
        <dd>{port.port} <span>{port.program}</span></dd>
        <div class="tools">
          <IconButton icon="box-out" label={t('port-open', { port: port.port })} onclick={() => openPage(urlOf(port))} />
          {@render copy(t('port-copy'), urlOf(port))}
          <IconButton icon="power" label={t('port-stop', { program: port.program })} onclick={() => ask({ kind: 'stop-port', port })} />
        </div>
      {/each}
    </dl>
    <AgentRows {task} {live} full onShow={(agent) => { hide(); acts.show(agent); }} />
    {#if task.note.trim()}<div class="note"><Markdown text={task.note} copy={t('chat-copy')} onLink={openPage} onCopy={host.copy} /></div>{/if}
    <div class="end"><Button label={t('task-note')} size="small" onclick={() => task && ask({ kind: 'note', task })} /></div>
  </div>
{/if}

<style>
  div[popover] {
    --gap: var(--space-2);
    top: var(--y);
    left: calc(var(--x) + var(--gap));
    box-sizing: border-box;
    flex-direction: column;
    gap: var(--space-2);
    width: 320px;
    max-height: min(70vh, 560px);
    margin: 0;
    padding: var(--space-3);
    outline: none;
    border: 1px solid var(--line);
    border-radius: var(--radius-l);
    background: var(--panel);
    box-shadow: var(--shadow-float);
    color: var(--fg);
    font-size: var(--text-m);
    /* 窓の右と下にはみ出す分だけ、内側にずらす（100% は自分の大きさ） */
    translate: min(0px, 100vw - 100% - var(--x) - 2 * var(--gap)) min(0px, 100vh - 100% - var(--y) - var(--gap));
  }

  div[popover]:popover-open {
    display: flex;
  }

  h3 {
    flex: none;
    margin: 0;
    font-size: var(--text-l);
    font-weight: 600;
    line-height: 1.5;
    overflow-wrap: anywhere;
  }

  dl {
    display: grid;
    flex: none;
    grid-template-columns: auto minmax(0, 1fr) auto;
    gap: 2px var(--space-2);
    align-items: center;
    margin: 0;
    font-size: var(--text-s);
    line-height: 24px;
  }

  dt {
    grid-column: 1;
    color: var(--muted);
  }

  dd {
    overflow: hidden;
    grid-column: 2;
    margin: 0;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  /* 見分けたいのは後ろのほうなので、入りきらないときは、前を切る。文字の前後の &lrm; は、記号の向きのため（bdi などの要素で包むと、WebKit では「…」が文字に重なる） */
  .path {
    direction: rtl;
    text-align: end;
  }

  dd span {
    color: var(--muted);
  }

  .tools {
    display: flex;
  }

  .note {
    overflow-y: auto;
    padding-block-start: var(--space-2);
    border-block-start: 1px solid var(--line);
  }

  .end {
    display: flex;
    flex: none;
    justify-content: end;
  }
</style>
