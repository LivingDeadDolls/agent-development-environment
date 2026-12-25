<script lang="ts">
  import { onMount } from 'svelte';
  import type { Chat } from '../../app/chat.svelte.ts';
  import { getTranslate } from '../../app/context.ts';
  import Icon from '../../components/Icon.svelte';
  import PermissionCard from './PermissionCard.svelte';
  import QuestionCard from './QuestionCard.svelte';

  /** エージェントが、答えを待っているもの。やり取りの number 番。 */
  let { chat, number, openLink }: { chat: Chat; number: number; openLink: (href: string) => void } = $props();
  const t = getTranslate();
  const item = $derived(chat.item(number));
  /** サブエージェントの確認なら、その名前。親の会話で答えるので、誰のことか分かるように */
  const from = $derived.by(() => {
    const within = chat.view?.asked.find((one) => one.number === number)?.within;
    if (within === undefined) return null;
    const own = chat.view?.subagents.find((one) => one.number === within)?.item;
    return (own?.type === 'subagent' && own.title) || t('chat-subagent');
  });
  /** 送っている途中。二重に答えない */
  let busy = $state(false);
  /** 答えると、次の確認が同じ所に出る。続けて押したものを、次の答えにしない */
  let settled = false;
  onMount(() => {
    const timer = setTimeout(() => (settled = true), 400);
    return () => clearTimeout(timer);
  });

  async function answer(value: unknown) {
    if (!settled) return;
    busy = true;
    await chat.answer(number, value);
    busy = false;
  }
</script>

{#if item?.type === 'permission' || item?.type === 'question'}
  <section aria-label={t('tab-blocked')}>
    {#if from}<p class="from"><Icon name="agents" size={13} />{from}</p>{/if}
    {#if item.type === 'permission'}
      <PermissionCard {chat} permission={item} {busy} {openLink} onAnswer={answer} />
    {:else}
      <QuestionCard question={item} {busy} onAnswer={answer} />
    {/if}
    {#if chat.view && chat.view.asks.length > 1}<p>{t('chat-ask-more', { count: chat.view.asks.length - 1 })}</p>{/if}
  </section>
{/if}

<style>
  section {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
    /* 低いペインでは、上（頼まれた中身）から順に見せて、全体を送る */
    overflow-y: auto;
    padding: var(--space-3);
    border: 1px solid var(--warn);
    border-radius: var(--radius-l);
    background: var(--panel);
    font-size: var(--text-m);
  }

  p {
    margin: 0;
    color: var(--muted);
    font-size: var(--text-s);
  }

  .from {
    display: flex;
    gap: var(--space-1);
    align-items: center;
  }
</style>
