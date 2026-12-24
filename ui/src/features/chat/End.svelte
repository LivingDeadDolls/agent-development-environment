<script lang="ts">
  import { getTranslate } from '../../app/context.ts';
  import type { Item } from '../../domain/chat.ts';

  /** 往復の終わり。かかった時間か、途中で終わった理由。 */
  let { result, seconds, detail }: Extract<Item, { type: 'end' }> = $props();
  const t = getTranslate();
  const took = $derived(t('chat-took', { minutes: Math.floor(seconds / 60), seconds: seconds % 60 }));
  const reason = $derived({ done: null, stopped: t('chat-end-stopped'), limit: t('chat-end-limit'), refused: t('chat-end-refused'), failed: t('chat-end-failed'), closed: t('chat-end-closed') }[result]);
</script>

<p class={{ bad: reason && result !== 'stopped' }}>{reason ?? took}</p>
{#if detail}<pre>{detail}</pre>{/if}

<style>
  p {
    margin: 0;
    color: var(--muted);
    font-size: var(--text-s);
  }

  .bad {
    color: var(--err);
    font-size: var(--text-m);
  }

  pre {
    overflow: auto;
    max-height: 30vh;
    margin: var(--space-1) 0 0;
    color: var(--muted);
    font-family: ui-monospace, Menlo, monospace;
    font-size: var(--text-s);
    white-space: pre-wrap;
    overflow-wrap: anywhere;
    user-select: text;
  }
</style>
