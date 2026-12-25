<script lang="ts">
  import { onMount, untrack } from 'svelte';
  import { ChatFind } from '../../app/chat-find.svelte.ts';
  import type { Chat } from '../../app/chat.svelte.ts';
  import { getTranslate } from '../../app/context.ts';
  import FindBar from '../../components/FindBar.svelte';
  import { mark, unmark } from './marks.ts';
  import type Timeline from './Timeline.svelte';

  /** 会話の中の検索。まだ読んでいない古いものと、閉じてある作業の中も探す。 */
  let { chat, timeline, onClose }: { chat: Chat; timeline: Timeline; onClose: () => void } = $props();
  const t = getTranslate();
  const find = untrack(() => new ChatFind(chat));
  let bar: FindBar;
  export const focus = () => bar.focus();

  async function seek(text: string, direction: 'older' | 'newer') {
    const any = await find.find(text, direction);
    if (!any || !find.now) return void mark(timeline.body(), find);
    await timeline.show(find.now.number);
    const place = mark(timeline.body(), find);
    if (place) timeline.bring(place);
  }

  onMount(() => {
    // 続きが届いたり、まとまりを開いたりすると、印を付けた文字が作り直される
    let asked = 0;
    const changed = new MutationObserver(() => {
      cancelAnimationFrame(asked);
      asked = requestAnimationFrame(() => mark(timeline.body(), find));
    });
    changed.observe(timeline.body(), { childList: true, characterData: true, subtree: true });
    return () => {
      changed.disconnect();
      cancelAnimationFrame(asked);
      unmark();
    };
  });
</script>

<div>
  <FindBar bind:this={bar} {t} label={t('chat-find')} found={{ count: find.found.length, index: find.more || !find.now ? 0 : find.at + 1 }} onFind={seek} {onClose} />
</div>

<style>
  /* 高さを取らずに、やり取りの右上に重ねる */
  div {
    position: relative;
    z-index: 1;
    height: 0;
  }

  :global(::highlight(chat-found)) {
    background-color: var(--match);
  }

  :global(::highlight(chat-found-now)) {
    background-color: var(--match-current);
  }
</style>
