<script lang="ts">
  import { onMount, tick } from 'svelte';
  import type { Chat, Entry } from '../../app/chat.svelte.ts';
  import { getTranslate } from '../../app/context.ts';
  import { rowsOf, type Row } from '../../domain/chat.ts';
  import CompactionRow from './CompactionRow.svelte';
  import End from './End.svelte';
  import Notice from './Notice.svelte';
  import PictureRow from './PictureRow.svelte';
  import Reply from './Reply.svelte';
  import ToEnd from './ToEnd.svelte';
  import Work from './Work.svelte';

  /** やり取り。最後のほうだけを読んでおき、上にさかのぼると、続きを読む。一番下にいる間は、書かれるのに付いていく。 */
  let { chat, openLink }: { chat: Chat; openLink: (href: string) => void } = $props();
  const t = getTranslate();
  let shown: Row<Entry>[] = [];
  const rows = $derived.by(() => (shown = rowsOf(chat.entries, shown)));
  const last = $derived(rows.at(-1));
  const working = $derived(chat.view?.phase === 'working' || chat.view?.phase === 'stopping');

  /** 上の端からこれより近づいたら、続きを読む（px） */
  const EARLY = 800;

  let box: HTMLDivElement;
  let content: HTMLDivElement;
  /** 一番下にいて、書かれるのに付いていくか */
  let following = $state(true);
  /** 一番下を離れたときの、最後のやり取り */
  let left = $state(0);
  const newest = $derived(chat.entries.at(-1)?.number ?? 0);
  const leave = () => {
    if (following) left = newest;
    following = false;
  };
  /** 最後に見た、送った量と、見える高さ */
  let seen = { top: 0, view: 0 };
  const look = () => (seen = { top: box.scrollTop, view: box.clientHeight });

  /** 一番下へ送り、そこから付いていく。 */
  export function toEnd() {
    following = true;
    box.scrollTop = box.scrollHeight;
    look();
  }

  /** やり取りを並べている要素。探した文字に印を付けるのに使う */
  export const body = () => content;

  /** number 番のやり取りを、見える所に出す。古くてまだ読んでいなければ、読んでから。 */
  export async function show(number: number) {
    leave();
    await chat.reach(number);
    chat.shown = { number };
    await tick();
    const row = content.querySelector(`[data-number="${number}"]`);
    if (!row) return;
    bring(row);
    // 見えていなかった行は、描かれて初めて高さが決まる
    await new Promise(requestAnimationFrame);
    bring(row);
  }

  /** 見えていなければ、真ん中（収まらなければ、上の端から）に出す。 */
  export function bring(place: Element | Range) {
    const [{ top, bottom, height }, view] = [place.getBoundingClientRect(), box.getBoundingClientRect()];
    if (top < view.top || bottom > view.bottom) box.scrollTop += height > view.height ? top - view.top : (top + bottom - view.top - view.bottom) / 2;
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
    else if (scrollTop < seen.top && clientHeight === seen.view) leave();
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

<!-- tabindex: キーボードだけでも送れるように -->
<!-- svelte-ignore a11y_no_noninteractive_tabindex -->
<div class="box" bind:this={box} {onscroll} role="region" aria-label={t('chat-timeline')} tabindex="0">
  <div class="content" bind:this={content} data-pictures>
    {#each rows as row (row.key)}
      <div class="row" data-number={'entry' in row ? row.key : undefined}>
        {#if 'work' in row}
          <Work {chat} entries={row.work} live={working && row === last} {openLink} />
        {:else if row.entry.item.type === 'user'}
          <p class="user" data-words>{row.entry.text}</p>
        {:else if row.entry.item.type === 'agent'}
          {#if row.entry.text.trim()}<Reply text={row.entry.text} writing={working && row === last} {openLink} />{/if}
        {:else if row.entry.item.type === 'image'}
          <PictureRow {chat} number={row.key} />
        {:else if row.entry.item.type === 'end'}
          <End {chat} number={row.key} item={row.entry.item} last={row === last} />
        {:else if row.entry.item.type === 'compaction'}
          <CompactionRow compaction={row.entry.item} alive={chat.view?.phase !== 'idle'} {openLink} />
        {:else if row.entry.item.type === 'notice' || row.entry.item.type === 'note'}
          <Notice item={row.entry.item} />
        {/if}
      </div>
    {/each}
  </div>
</div>
{#if !following}<ToEnd fresh={newest > left} onclick={toEnd} />{/if}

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
    width: fit-content;
    max-width: 85%;
    margin: var(--space-2) 0 var(--space-2) auto;
    padding: var(--space-2) var(--space-3);
    border-radius: var(--radius-xl);
    background: var(--raised);
    line-height: 1.6;
    overflow-wrap: anywhere;
    white-space: pre-wrap;
    user-select: text;
  }
</style>
