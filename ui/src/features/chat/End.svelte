<script lang="ts">
  import type { Chat, Entry } from '../../app/chat.svelte.ts';
  import { getHost, getTranslate } from '../../app/context.ts';
  import Button from '../../components/Button.svelte';
  import CopyButton from '../../components/CopyButton.svelte';
  import IconButton from '../../components/IconButton.svelte';
  import type { Item, Worked } from '../../domain/chat.ts';

  /** 往復の終わり。かかった時間か、途中で終わった理由。last は、やり取りの一番終わりか。reply は、この往復の最後の返事で、書かれたまま（Markdown で）写せる。 */
  interface Props {
    chat: Chat;
    number: number;
    item: Extract<Item, { type: 'end' }>;
    last: boolean;
    reply?: Entry;
    onWork: (work: Worked) => void;
  }
  let { chat, number, item, last, reply, onWork }: Props = $props();
  const t = getTranslate();
  const host = getHost();
  const { result, seconds, detail, spot, work } = $derived(item);
  const took = $derived(t('chat-took', { minutes: Math.floor(seconds / 60), seconds: seconds % 60 }));
  const reason = $derived({ done: null, stopped: t('chat-end-stopped'), limit: t('chat-end-limit'), refused: t('chat-end-refused'), quota: t('chat-end-quota'), failed: t('chat-end-failed'), closed: t('chat-end-closed') }[result]);
  const view = $derived(chat.view);
  /** 送信を待っているものがあれば、そちらのボタンで続ける。始められない理由が出ていれば、先にそれを直す */
  const resumable = $derived(last && chat.resting && !['done', 'refused'].includes(result) && !view?.queue.length && !view?.problem);
  /** 一番終わりなら、位置を知らせない相手でも、全部を写せる */
  const forkable = $derived(!!spot || (last && chat.resting && !!view?.can.fork));
</script>

<div class="line">
  <p class={{ bad: reason && result !== 'stopped' }}>{reason ?? took}</p>
  {#if work?.files}<button type="button" tabindex="0" onclick={() => onWork(work)}>{t('chat-changed', { count: work.files, added: work.added, deleted: work.deleted })}</button>{/if}
  {#if resumable}<Button label={t('chat-continue')} size="small" onclick={() => chat.resume()} />{/if}
  <span class="actions">
    {#if reply}<CopyButton label={t('chat-copy-reply')} onclick={() => host.copy(reply.text)} />{/if}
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

  button {
    border-radius: var(--radius-s);
    color: var(--muted);
    font-size: var(--text-s);
    text-decoration: underline;
    text-decoration-color: var(--line);
    text-underline-offset: 3px;
  }

  button:hover {
    color: var(--fg);
  }

  button:focus-visible {
    outline: 2px solid var(--focus);
    outline-offset: 1px;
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
