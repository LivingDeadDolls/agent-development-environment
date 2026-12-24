<script lang="ts">
  import type { Chat } from '../../app/chat.svelte.ts';
  import { getTranslate } from '../../app/context.ts';
  import Button from '../../components/Button.svelte';
  import type { Problem } from '../../domain/chat.ts';

  /** エージェントを始められない理由と、直すためのボタン。name は、相手の表示名。 */
  let { chat, problem, name }: { chat: Chat; problem: Problem; name: string } = $props();
  const t = getTranslate();
  let busy = $state(false);
  const title = $derived({ setup: t('chat-setup-title', { agent: name }), auth: t('chat-auth-title', { agent: name }), version: t('chat-version-title', { agent: name }), failed: t('chat-problem-title', { agent: name }) }[problem.kind]);

  async function fix() {
    busy = true;
    await (problem.kind === 'setup' ? chat.setUp() : chat.wake());
    busy = false;
  }
</script>

<div class="problem" role="status">
  <div>
    <b>{title}</b>
    {#if problem.kind === 'auth'}<span>{t('chat-auth-detail', { agent: name })}</span>{/if}
    {#if problem.detail}<span class="detail">{problem.detail}</span>{/if}
  </div>
  {#if problem.kind === 'setup'}
    <Button label={busy ? t('chat-setup-busy') : t('chat-setup-submit')} primary size="small" disabled={busy} onclick={fix} />
  {:else}
    <Button label={t('chat-retry')} size="small" disabled={busy} onclick={fix} />
  {/if}
</div>

<style>
  .problem {
    display: flex;
    /* 狭いペインでは、ボタンを文の下に回す */
    flex-wrap: wrap;
    gap: var(--space-2);
    align-items: center;
    padding: var(--space-2) var(--space-3);
    border: 1px solid var(--line);
    border-radius: var(--radius-l);
    background: var(--raised);
    font-size: var(--text-m);
    line-height: 1.6;
  }

  .problem > div {
    display: grid;
    flex: 1 1 240px;
    min-width: 0;
    overflow-wrap: anywhere;
    user-select: text;
  }

  b {
    font-weight: 600;
  }

  span {
    color: var(--muted);
  }

  .detail {
    overflow-y: auto;
    max-height: 20vh;
    white-space: pre-wrap;
  }
</style>
