<script lang="ts">
  import { onMount } from 'svelte';
  import type { Chat } from '../../app/chat.svelte.ts';
  import { toMessage } from '../../app/to-message.ts';
  import Picture from './Picture.svelte';

  /** エージェントが返事として出した画像。中身は大きいので、近くまで送ったときに読む。 */
  let { chat, number }: { chat: Chat; number: number } = $props();
  let box: HTMLDivElement;
  let src = $state('');

  async function read() {
    try {
      const image = (await chat.port.detail(chat.id, number))?.content.find((one) => one.type === 'image');
      if (image) src = `data:${image.mime};base64,${image.data}`;
    } catch (e) {
      chat.error = toMessage(e);
    }
  }

  onMount(() => {
    const near = new IntersectionObserver(
      ([entry]) => {
        if (!entry?.isIntersecting) return;
        near.disconnect();
        void read();
      },
      { rootMargin: '800px' },
    );
    near.observe(box);
    return () => near.disconnect();
  });
</script>

<div bind:this={box}>{#if src}<Picture {src} />{/if}</div>
