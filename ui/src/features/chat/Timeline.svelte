<script lang="ts">
  import { onMount, tick } from 'svelte';
  import type { Chat, Entry } from '../../app/chat.svelte.ts';
  import { getHost, getTranslate } from '../../app/context.ts';
  import Markdown from '../../components/Markdown.svelte';
  import { rowsOf, type Numbered, type Row, type Worked } from '../../domain/chat.ts';
  import CompactionRow from './CompactionRow.svelte';
  import End from './End.svelte';
  import Rewound from './Rewound.svelte';
  import UserRow from './UserRow.svelte';
  import Notice from './Notice.svelte';
  import Work from './Work.svelte';

  /** やり取り。最後のほうだけを読んでおき、上にさかのぼると、続きを読む。一番下にいる間は、書かれるのに付いていく。 */
  interface Props {
    chat: Chat;
    openLink: (href: string) => void;
    /** サブエージェントの中を見る */
    onOpen: (one: Numbered) => void;
    /** 1 往復で変わったものを、差分で見せる。サブエージェントの中には、往復の区切りが無い */
    onWork?: (work: Worked) => void;
    /** 戻してよいか確かめる。null なら、前に戻したのを、元に戻す。無ければ、戻せない */
    onRewind?: (number: number | null) => void;
  }
  let { chat, openLink, onOpen, onWork = () => {}, onRewind }: Props = $props();
  const t = getTranslate();
  const host = getHost();
  let shown: Row<Entry>[] = [];
  const rows = $derived.by(() => (shown = rowsOf(chat.entries, shown)));
  const last = $derived(rows.at(-1));
  const idle = $derived(chat.view?.phase === 'idle' || chat.view?.phase === 'ready');
  /** 元に戻せるのは、最後に戻したものだけ */
  const lastRewound = $derived(rows.findLast((row) => 'entry' in row && row.entry.item.type === 'rewound'));
  /** この前まで戻れる指示か。一番初めの指示なら、位置を知らされていなくても、何も話していない会話に戻れる */
  function rewindable({ number, item }: Entry): boolean {
    if (!onRewind || !idle || item.type !== 'user' || item.steered) return false;
    return (!!item.spot && !!chat.view?.can.fork) || (!chat.more && chat.entries.find(({ item }) => item.type === 'user')?.number === number);
  }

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
          <Work {chat} entries={row.work} live={chat.writing && row === last} {openLink} {onOpen} />
        {:else if row.entry.item.type === 'user'}
          <UserRow text={row.entry.text} onRewind={rewindable(row.entry) ? () => onRewind?.(row.key) : null} />
        {:else if row.entry.item.type === 'agent'}
          {@render said(row.entry)}
        {:else if row.entry.item.type === 'end'}
          <End {chat} number={row.key} item={row.entry.item} last={row === last} {onWork} />
        {:else if row.entry.item.type === 'rewound'}
          <Rewound turns={row.entry.item.turns} onUndo={idle && chat.view?.undo && row === lastRewound ? () => onRewind?.(null) : null} />
        {:else if row.entry.item.type === 'compaction'}
          <CompactionRow compaction={row.entry.item} alive={chat.view?.phase !== 'idle'} {openLink} />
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
</style>
