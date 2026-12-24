<script lang="ts">
  import { getTranslate } from '../../app/context.ts';
  import IconButton from '../../components/IconButton.svelte';

  /** 利用者の指示。onRewind があれば、この前まで戻って、やり直せる。 */
  let { text, onRewind }: { text: string; onRewind: (() => void) | null } = $props();
  const t = getTranslate();
</script>

<div>
  {#if onRewind}<span><IconButton icon="rotate-left" size={13} label={t('chat-rewind')} onclick={onRewind} /></span>{/if}
  <p>{text}</p>
</div>

<style>
  div {
    display: flex;
    gap: var(--space-1);
    align-items: flex-end;
    justify-content: flex-end;
    margin-block: var(--space-2);
  }

  p {
    max-width: 85%;
    margin: 0;
    padding: var(--space-2) var(--space-3);
    border-radius: var(--radius-xl);
    background: var(--raised);
    line-height: 1.6;
    overflow-wrap: anywhere;
    white-space: pre-wrap;
    user-select: text;
  }

  /* 指示ごとに並ぶと目立ちすぎるので、乗せたときと、キーボードで来たときに見せる */
  span {
    opacity: 0;
  }

  div:hover span,
  span:focus-within {
    opacity: 1;
  }
</style>
