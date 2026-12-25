<script lang="ts">
  import type { Chat } from '../../app/chat.svelte.ts';
  import { getHost, getTranslate } from '../../app/context.ts';
  import Button from '../../components/Button.svelte';
  import CopyButton from '../../components/CopyButton.svelte';
  import IconButton from '../../components/IconButton.svelte';
  import type { Item } from '../../domain/chat.ts';

  /** 往復の終わり。かかった時間か、途中で終わった理由。last は、やり取りの一番終わりか。 */
  let { chat, number, item, last }: { chat: Chat; number: number; item: Extract<Item, { type: 'end' }>; last: boolean } = $props();
  const t = getTranslate();
  const host = getHost();
  /** この往復の、最後の返事を、書かれたまま（Markdown で）写す */
  function copy() {
    const reply = chat.entries.findLast((entry) => entry.number < number && ['agent', 'user'].includes(entry.item.type));
    if (reply?.item.type === 'agent') host.copy(reply.text);
  }
  const { result, seconds, detail, spot } = $derived(item);
  const took = $derived(t('chat-took', { minutes: Math.floor(seconds / 60), seconds: seconds % 60 }));
  const reason = $derived({ done: null, stopped: t('chat-end-stopped'), limit: t('chat-end-limit'), refused: t('chat-end-refused'), failed: t('chat-end-failed'), closed: t('chat-end-closed') }[result]);
  const view = $derived(chat.view);
  const idle = $derived(view?.phase === 'idle' || view?.phase === 'ready');
  /** 送信を待っているものがあれば、そちらのボタンで続ける。始められない理由が出ていれば、先にそれを直す */
  const resumable = $derived(last && idle && !['done', 'refused'].includes(result) && !view?.queue.length && !view?.problem);
  /** 一番終わりなら、位置を知らせない相手でも、全部を写せる */
  const forkable = $derived(!!spot || (last && idle && !!view?.can.fork));
</script>

<div class="line">
  <p class={{ bad: reason && result !== 'stopped' }}>{reason ?? took}</p>
  {#if resumable}<Button label={t('chat-continue')} size="small" onclick={() => chat.resume()} />{/if}
  <span class="actions">
    {#if result === 'done'}<CopyButton label={t('chat-copy-reply')} onclick={copy} />{/if}
    {#if forkable}<IconButton icon="branch" size={13} label={t('chat-fork')} onclick={() => chat.fork(number)} />{/if}
  </span>
</div>
{#if detail}<pre data-words>{detail}</pre>{/if}

<style>
  .line {
    display: flex;
    gap: var(--space-2);
    align-items: center;
    min-height: 24px;
  }

  p {
    margin: 0;
    color: var(--muted);
    font-size: var(--text-s);
  }

  .bad {
    color: var(--err);
    font-size: var(--text-m);
  }

  /* 返事ごとに並ぶと目立ちすぎるので、乗せたときと、キーボードで来たときに見せる */
  .actions {
    display: flex;
    opacity: 0;
  }

  .line:hover .actions,
  .actions:focus-within {
    opacity: 1;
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
