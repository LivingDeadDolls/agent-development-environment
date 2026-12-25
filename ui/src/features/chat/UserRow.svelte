<script lang="ts">
  import type { Chat } from '../../app/chat.svelte.ts';
  import { getTranslate } from '../../app/context.ts';
  import IconButton from '../../components/IconButton.svelte';
  import type { Attachment } from '../../domain/draft.ts';
  import Attachments from './Attachments.svelte';

  /** 利用者の指示と、付けたもの。onRewind があれば、この前まで戻って、やり直せる。 */
  let { chat, text, attachments, onRewind }: { chat: Chat; text: string; attachments: Attachment[]; onRewind: (() => void) | null } = $props();
  const t = getTranslate();
</script>

<div class="row">
  {#if onRewind}<span><IconButton icon="rotate-left" size={13} label={t('chat-rewind')} onclick={onRewind} /></span>{/if}
  <div class="said">
    {#if attachments.length}<Attachments {chat} items={attachments} />{/if}
    {#if text}<p data-words>{text}</p>{/if}
  </div>
</div>

<style>
  .row {
    display: flex;
    gap: var(--space-1);
    align-items: flex-end;
    justify-content: flex-end;
    margin-block: var(--space-2);
  }

  .said {
    display: grid;
    gap: var(--space-2);
    max-width: 85%;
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

  /* 指示ごとに並ぶと目立ちすぎるので、乗せたときと、キーボードで来たときに見せる */
  span {
    opacity: 0;
  }

  .row:hover span,
  span:focus-within {
    opacity: 1;
  }
</style>
