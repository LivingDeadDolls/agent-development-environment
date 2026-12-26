<script lang="ts">
  import { tick } from 'svelte';
  import { getPlugins, getTranslate } from '../../app/context.ts';
  import { everySecond } from '../../app/every-second.ts';
  import { statusLabel } from '../../app/status-label.ts';
  import type { Tabs } from '../../app/tabs.svelte.ts';
  import { single } from '../../components/clicks.ts';
  import IconButton from '../../components/IconButton.svelte';
  import Menu from '../../components/Menu.svelte';
  import NameInput from '../../components/NameInput.svelte';
  import StatusMark from '../../components/StatusMark.svelte';
  import { duration, headingName, valueOf, type Pane } from '../../domain/layout.ts';
  import type { TabKind } from './kind.ts';
  import { createOpening } from './opening.ts';
  import TabIcon from './TabIcon.svelte';

  /** ペインの見出し。ターミナルなら、名前を変えられ、中のプログラムの情報（プラグインが付けたもの）も出す。used は、使っているペインか。covered の間は、調べない。 */
  interface Props {
    task: number;
    pane: Pane;
    kind: TabKind;
    divided: boolean;
    used: boolean;
    covered: boolean;
    tabs: Tabs;
  }
  let { task, pane, kind, divided, used, covered, tabs }: Props = $props();
  const t = getTranslate();
  const plugins = getPlugins();
  const opening = createOpening(() => tabs);
  const terminal = $derived(pane.kind === 'terminal');
  const label = $derived(tabs.label(pane));
  const status = $derived(tabs.status(pane));
  const heading = $derived(tabs.heading(pane));
  const agent = $derived(plugins.agentName(label.command));

  /** 中のプログラムが今いるフォルダの名前 */
  let folder = $state<string | null>(null);
  const asks = $derived(terminal && !covered && !pane.title && !heading?.name && (agent !== null || !tabs.title(pane)));
  $effect(() => (asks ? everySecond(async () => void (folder = await tabs.folder(pane))) : undefined));
  const name = $derived((terminal && headingName(pane.title, heading, tabs.title(pane), agent, folder)) || kind.title(label));

  let now = $state(Date.now() / 1000);
  const items = $derived([...(heading?.items ?? []), ...(heading?.more ?? [])]);
  const run = $derived(tabs.run(pane));
  const ran = $derived(run && { label: run.end === null ? t('tab-working') : run.result === 'done' ? t('tab-done') : run.result === 'error' ? t('tab-error') : t('run-stopped'), time: duration((run.end ?? now * 1000) / 1000 - run.start / 1000) });
  /** 中のプログラムが動き始めた時刻 */
  let started = $state<number | null>(null);
  const start = $derived(covered ? undefined : run?.start);
  $effect(() => {
    if (start !== undefined) void tabs.started(pane).then((at) => (started = at));
  });
  const ticks = $derived(!covered && (!!run || items.some(({ until }) => until)));
  $effect(() => (ticks ? everySecond(async () => void (now = Date.now() / 1000)) : undefined));
  const all = $derived([...(ran ? [`${ran.label}: ${ran.time}`] : []), ...items.map((item) => `${item.title}: ${valueOf(item, now)}`), ...(run && started !== null ? [`${t('run-session')}: ${duration(now - started)}`] : [])].join('\n'));

  let naming = $state(false);
  async function named(title: string | null) {
    naming = false;
    if (title !== null) await tabs.rename(pane.id, title);
    await tick();
    // ほかの所を押して決めたときは、そこに残す
    if (used && (document.activeElement ?? document.body) === document.body) await tabs.refocus();
  }

  /** 見出しを押しても、ターミナルからキーボードを奪わない */
  function press(event: MouseEvent) {
    event.preventDefault();
    if (!used) void tabs.focus(pane.id);
  }

  /** 広げられるのは、使っているペインだけ */
  async function zoom() {
    if (!used) await tabs.focus(pane.id);
    if (used) tabs.zoom();
  }
  const close = single(() => void tabs.closePane(pane));
</script>

<div class="head" role="presentation" onmousedown={press}>
  {#if status}<StatusMark {status} label={statusLabel(t, status)} detail={tabs.message(pane)} size={12} />{/if}
  <TabIcon icon={kind.icon} command={label.command} size={12} />
  {#if naming}
    <!-- 欄の中を押したときは、文字を選べるように -->
    <div class="input" role="presentation" onmousedown={(event) => event.stopPropagation()}><NameInput label={t('pane-rename', { name })} value={name} blank onDone={named} /></div>
  {:else}
    {#if terminal}
      <button type="button" class="name" aria-label={t('pane-rename', { name })} data-tooltip={name} onclick={() => (naming = true)}>{name}</button>
    {:else}
      <span class="name">{name}</span>
    {/if}
    <!-- 入りきらないものは、次の行に送られて隠れる -->
    <div class="items">
      {#if ran}<span data-tooltip={all}>{ran.label}<time>{ran.time}</time></span>{/if}
      {#each heading?.items ?? [] as item (item.title)}
        <span data-tooltip={all}>{#if !item.alone}<i>{item.title}</i>{/if}{valueOf(item, now)}</span>
      {/each}
    </div>
  {/if}
  {#if divided}<IconButton icon={tabs.zoomed === null ? 'expand' : 'collapse'} size={12} label={tabs.zoomed === null ? t('pane-zoom') : t('pane-unzoom')} onclick={zoom} />{/if}
  <Menu icon="split-right" size={12} label={t('tab-split')} items={opening.splits(task, pane.id)} onopen={() => opening.ask(task)} />
  <IconButton icon="close" size={12} label={t('tab-close', { tab: name })} onclick={close} />
</div>

<style>
  /* 左は、ターミナルの文字とそろえる */
  .head {
    display: flex;
    flex: none;
    gap: var(--space-1);
    align-items: center;
    height: 24px;
    padding-inline: var(--space-2) var(--space-1);
    color: var(--muted);
    font-size: var(--text-s);
  }

  .name {
    overflow: hidden;
    min-width: 0;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  button.name:hover {
    color: var(--fg);
  }

  .input {
    flex: 1;
    min-width: 0;
    color: var(--fg);
  }

  .items {
    display: flex;
    flex: 1 1 0;
    flex-wrap: wrap;
    column-gap: var(--space-3);
    justify-content: flex-end;
    overflow: hidden;
    min-width: 0;
    height: 24px;
    font-variant-numeric: tabular-nums;
    line-height: 24px;
    white-space: nowrap;
  }

  /* これが無いと、1 つ目だけは、入りきらなくても次の行に送られない */
  .items::before {
    width: 0;
    height: 24px;
    content: '';
  }

  .items > span {
    flex: none;
  }

  /* 桁が増えても、左の文字が動かない幅（59m 59s） */
  time {
    display: inline-block;
    min-width: 7ch;
    text-align: end;
  }

  i {
    margin-inline-end: var(--space-1);
    font-style: normal;
    opacity: 0.7;
  }
</style>
