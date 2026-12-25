<script lang="ts">
  import { onMount, tick } from 'svelte';
  import type { Chat, Entry } from '../../app/chat.svelte.ts';
  import { getTranslate } from '../../app/context.ts';
  import { holdPlace, nearbyIn } from '../../components/nearby.ts';
  import { rowsOf, type Numbered, type Row, type Worked } from '../../domain/chat.ts';
  import CompactionRow from './CompactionRow.svelte';
  import End from './End.svelte';
  import Rewound from './Rewound.svelte';
  import UserRow from './UserRow.svelte';
  import Notice from './Notice.svelte';
  import PictureRow from './PictureRow.svelte';
  import Reply from './Reply.svelte';
  import { Nearness, provideNearness } from './room.svelte.ts';
  import ToEnd from './ToEnd.svelte';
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
  let shown: Row<Entry>[] = [];
  const rows = $derived.by(() => (shown = rowsOf(chat.entries, shown)));
  const last = $derived(rows.at(-1));
  /** 元に戻せるのは、最後に戻したものだけ */
  const lastRewound = $derived(rows.findLast((row) => 'entry' in row && row.entry.item.type === 'rewound'));
  /** この前まで戻れる指示か。一番初めの指示なら、位置を知らされていなくても、何も話していない会話に戻れる */
  function rewindable({ number, item }: Entry): boolean {
    if (!onRewind || !chat.resting || item.type !== 'user' || item.steered) return false;
    return (!!item.spot && !!chat.view?.can.fork) || (!chat.more && chat.entries.find(({ item }) => item.type === 'user')?.number === number);
  }

  /** i 番目の行で終わる往復の、最後の返事 */
  function replyBefore(i: number): Entry | undefined {
    for (const row of rows.slice(Math.max(0, i - 20), i).toReversed()) {
      if ('work' in row) continue;
      if (row.entry.item.type === 'agent') return row.entry;
      if (row.entry.item.type === 'user' || row.entry.item.type === 'end') return undefined;
    }
  }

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
  const near = provideNearness(new Nearness());
  /** 見える前に描いておく。WebKit は、見えてから描くので、仮の高さとの差だけ、見ている所が飛ぶ */
  const ahead = (row: HTMLElement) => near.nearby?.(row, (is) => (row.style.contentVisibility = is ? 'visible' : ''));
  /** 最後に見た、送った量と、見える高さ */
  let seen = { top: 0, view: 0 };
  const look = () => (seen = { top: box.scrollTop, view: box.clientHeight });
  const atEnd = () => box.scrollHeight - box.scrollTop - box.clientHeight < 2;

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
    const own = content.querySelector(`[data-number="${number}"]`);
    // 見えていなかった行は、描かれて初めて高さが決まる。まとまりの行を出してから、その中のものを出す
    for (const place of own ? [own.closest('[data-hold]')!, own] : []) {
      const [{ top, bottom }, view] = [place.getBoundingClientRect(), box.getBoundingClientRect()];
      if (bottom > view.top && top < view.bottom) continue;
      bring(place);
      await drawn();
    }
    if (atEnd()) following = true;
  }
  /** 次に描き終わるまで */
  export const drawn = () => new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(done)));

  /** 見えていなければ、真ん中（収まらなければ、上の端から）に出す。送ったら true。 */
  export function bring(place: Element | Range): boolean {
    const [{ top, bottom, height, left, right }, view, before] = [place.getBoundingClientRect(), box.getBoundingClientRect(), box.scrollTop];
    if (top < view.top || bottom > view.bottom) box.scrollTop += height > view.height ? top - view.top : (top + bottom - view.top - view.bottom) / 2;
    // 横に長いコードと表は、中だけが横に動く
    const wide = (place instanceof Range ? place.startContainer.parentElement : place)?.closest('pre, .table');
    const inner = wide?.getBoundingClientRect();
    if (wide && inner && (left < inner.left || right > inner.right)) wide.scrollLeft += left - inner.left - inner.width / 3;
    look();
    return Math.abs(box.scrollTop - before) > 1;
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
    const { scrollTop, clientHeight } = box;
    if (atEnd()) following = true;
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
    const { during, stop: release } = holdPlace(box, content, 0, { free: () => following, grows: true });
    const { nearby, stop } = nearbyIn(box, during);
    near.nearby = nearby;
    return () => {
      resized.disconnect();
      release();
      stop();
    };
  });
</script>

<!-- tabindex: キーボードだけでも送れるように -->
<!-- svelte-ignore a11y_no_noninteractive_tabindex -->
<div class="box" bind:this={box} {onscroll} role="region" aria-label={t('chat-timeline')} tabindex="0">
  <div class="content" bind:this={content} data-pictures>
    {#each rows as row, i (row.key)}
      <div class="row" data-hold data-number={'entry' in row ? row.key : undefined} {@attach ahead}>
        {#if 'work' in row}
          <Work {chat} entries={row.work} live={chat.writing && row === last} {openLink} {onOpen} />
        {:else if row.entry.item.type === 'user'}
          <UserRow {chat} text={row.entry.text} attachments={row.entry.item.attachments} onRewind={rewindable(row.entry) ? () => onRewind?.(row.key) : null} />
        {:else if row.entry.item.type === 'agent'}
          {#if row.entry.text.trim()}<Reply text={row.entry.text} writing={chat.writing && row === last} {openLink} />{/if}
        {:else if row.entry.item.type === 'image'}
          <PictureRow {chat} number={row.key} />
        {:else if row.entry.item.type === 'end'}
          <End {chat} number={row.key} item={row.entry.item} last={row === last} reply={replyBefore(i)} {onWork} />
        {:else if row.entry.item.type === 'rewound'}
          <Rewound turns={row.entry.item.turns} onUndo={chat.resting && chat.view?.undo && row === lastRewound ? () => onRewind?.(null) : null} />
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
</style>
