<script lang="ts">
  import type { Chat } from '../../app/chat.svelte.ts';
  import { getTranslate } from '../../app/context.ts';
  import Button from '../../components/Button.svelte';
  import type { Quota } from '../../domain/chat.ts';
  import { when } from './when.ts';

  /** 契約の枠を使い切った知らせ。戻ってから、自動で続けられる。 */
  let { chat, quota }: { chat: Chat; quota: Quota } = $props();
  const t = getTranslate();
</script>

<div role="status">
  <p>
    <b>{quota.resets ? t('chat-quota-resets', { time: when(quota.resets) }) : t('chat-quota')}</b>
    {#if quota.retry}<span>{t('chat-quota-waiting', { time: when(quota.retry) })}</span>{/if}
  </p>
  {#if quota.retry}
    <Button label={t('chat-quota-cancel')} size="small" onclick={() => chat.waitForQuota(false)} />
  {:else}
    <Button label={t('chat-quota-wait')} size="small" primary onclick={() => chat.waitForQuota(true)} />
  {/if}
</div>

<style>
  div {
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

  p {
    display: grid;
    flex: 1 1 240px;
    margin: 0;
  }

  b {
    font-weight: 600;
  }

  span {
    color: var(--muted);
  }
</style>
