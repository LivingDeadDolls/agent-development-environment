<script lang="ts">
  import { untrack } from 'svelte';
  import type { Chat } from '../../app/chat.svelte.ts';
  import { toMessage } from '../../app/to-message.ts';
  import Picture from './Picture.svelte';
  import { nearness } from './room.svelte.ts';

  /** エージェントが返事として出した画像。中身は大きいので、近くまで送ったときに読む。 */
  let { chat, number }: { chat: Chat; number: number } = $props();
  let box = $state<HTMLDivElement>();
  let src = $state('');
  const near = nearness(() => box);

  async function read() {
    try {
      const image = (await chat.port.detail(chat.id, number))?.content.find((one) => one.type === 'image');
      if (image) src = `data:${image.mime};base64,${image.data}`;
    } catch (e) {
      chat.error = toMessage(e);
    }
  }
  $effect(() => {
    if (near() && !untrack(() => src)) void read();
  });
</script>

<div bind:this={box}>{#if src}<Picture {src} />{/if}</div>
