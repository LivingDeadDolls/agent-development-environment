<script lang="ts">
  import { onMount, tick } from 'svelte';
  import type { Chat, Entry } from '../../app/chat.svelte.ts';
  import { getHost, getTranslate } from '../../app/context.ts';
  import Markdown from '../../components/Markdown.svelte';
  import { rowsOf, type Row } from '../../domain/chat.ts';
  import Attachments from './Attachments.svelte';
  import End from './End.svelte';
  import Notice from './Notice.svelte';
  import Work from './Work.svelte';

  /** やり取り。最後のほうだけを読んでおき、上にさかのぼると、続きを読む。一番下にいる間は、書かれるのに付いていく。 */
  let { chat, openLink }: { chat: Chat; openLink: (href: string) => void } = $props();
  const t = getTranslate();
  const host = getHost();
  let shown: Row<Entry>[] = [];
  const rows = $derived.by(() => (shown = rowsOf(chat.entries, shown)));
  const last = $derived(rows.at(-1));
  const working = $derived(chat.view?.phase === 'working' || chat.view?.phase === 'stopping');

  /** 上の端からこれより近づいたら、続きを読む（px） */
  const EARLY = 800;

  let box: HTMLDivElement;
  let content: HTMLDivElement;
  let following = true;
  /** 最後に見た、送った量と、見える高さ */
  let seen = { top: 0, view: 0 };
  const look = () => (seen = { top: box.scrollTop, view: box.clientHeight });

  /** 一番下へ送り、そこから付いていく。 */
  export function toEnd() {
    following = true;
    box.scrollTop = box.scrollHeight;
    look();
  }

  /** 続きを読む。上に足した分だけ、見ている所がずれないようにする（WebKit は、自分では直さない）。 */
  async function older() {
    const last = content.lastElementChild;
    const before = last?.getBoundingClientRect().top ?? 0;
    await chat.older();
    await tick();
    if (last?.isConnected && !following) box.scrollTop += last.getBoundingClientRect().top - before;
  }

  function onscroll() {
    const { scrollTop, scrollHeight, clientHeight } = box;
    if (scrollHeight - scrollTop - clientHeight < 2) following = true;
    // 上に動かしたら、付いていくのをやめる。見える高さも変わっていれば、許可の札などが出入りして、動いただけ
    else if (scrollTop < seen.top && clientHeight === seen.view) following = false;
    look();
    if (scrollTop < EARLY) void older();
  }

  onMount(() => {
    const resized = new ResizeObserver(() => {
      if (following) box.scrollTop = box.scrollHeight;
      look();
      // 読んだ分が短くて、送る余地が無い
      if (box.scrollHeight < box.clientHeight + EARLY) void older();
    });
    resized.observe(content);
    resized.observe(box);
    return () => resized.disconnect();
  });
</script>

{#snippet said(entry: Entry)}
  {#if entry.text.trim()}
    <Markdown text={entry.text} copy={t('chat-copy')} onLink={openLink} onCopy={host.copy} />
  {/if}
{/snippet}

<!-- tabindex: キーボードだけでも送れるように -->
<!-- svelte-ignore a11y_no_noninteractive_tabindex -->
<div class="box" bind:this={box} {onscroll} role="region" aria-label={t('chat-timeline')} tabindex="0">
  <div class="content" bind:this={content}>
    {#each rows as row (row.key)}
      <div class="row">
        {#if 'work' in row}
          <Work {chat} entries={row.work} live={working && row === last} {openLink} />
        {:else if row.entry.item.type === 'user'}
          <div class="user">
            {#if row.entry.item.attachments.length}<Attachments {chat} items={row.entry.item.attachments} />{/if}
            {#if row.entry.text}<p>{row.entry.text}</p>{/if}
          </div>
        {:else if row.entry.item.type === 'agent'}
          {@render said(row.entry)}
        {:else if row.entry.item.type === 'end'}
          <End {...row.entry.item} />
        {:else if row.entry.item.type === 'notice' || row.entry.item.type === 'note'}
          <Notice item={row.entry.item} />
        {/if}
      </div>
    {/each}
  </div>
</div>

<style>
  .box {
    flex: 1;
    overflow-y: auto;
    min-height: 0;
    outline: none;
    overflow-anchor: none;
    /* スクロールバーが出ても、入力欄とそろうように */
    scrollbar-gutter: stable both-edges;
  }

  .content {
    box-sizing: border-box;
    max-width: 800px;
    min-height: 100%;
    margin-inline: auto;
    padding: var(--space-4) var(--space-4) var(--space-2);
  }

  /* 見えていないものは、配置を計算しない（長い会話で、打つのが遅くならないように） */
  .row {
    padding-block: 6px;
    content-visibility: auto;
    contain-intrinsic-size: auto none auto 48px;
  }

  .row:empty {
    display: none;
  }

  .user {
    display: grid;
    gap: var(--space-2);
    width: fit-content;
    max-width: 85%;
    margin: var(--space-2) 0 var(--space-2) auto;
    padding: var(--space-2) var(--space-3);
    border-radius: var(--radius-xl);
    background: var(--raised);
  }

  p {
    margin: 0;
    line-height: 1.6;
    overflow-wrap: anywhere;
    white-space: pre-wrap;
    user-select: text;
  }
</style>
