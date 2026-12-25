<script lang="ts">
  import type { Chat } from '../../app/chat.svelte.ts';
  import { getTranslate } from '../../app/context.ts';
  import type { View } from '../../domain/chat.ts';
  import Elapsed from './Elapsed.svelte';
  import Spinner from './Spinner.svelte';
  import Steps from './Steps.svelte';

  /** 今していること。かかっている時間と、今の往復の作業リスト。 */
  let { chat, view }: { chat: Chat; view: View } = $props();
  const t = getTranslate();
  /** 作業リスト。終わったら、やり取りの中で見る。答えを待っている間は、頼まれた中身に場所を譲る */
  const steps = $derived.by(() => {
    if (view.phase !== 'working' || view.asks.length) return [];
    const start = chat.entries.findLastIndex(({ item }) => item.type === 'user' && !item.steered);
    const plan = chat.entries.findLast(({ item }, i) => i > start && item.type === 'plan')?.item;
    return plan?.type === 'plan' ? plan.steps : [];
  });
</script>

{#if view.phase !== 'idle' && view.phase !== 'ready' && !view.asks.length}
  <div class="now" role="status">
    <Spinner />
    {#if view.phase === 'starting'}{t('chat-starting')}{:else if view.phase === 'stopping'}{t('chat-stopping')}{:else}<Elapsed since={view.since ?? 0} />{/if}
  </div>
{/if}
{#if steps.length}<div class="steps"><Steps {steps} /></div>{/if}

<style>
  .now {
    display: flex;
    gap: var(--space-2);
    align-items: center;
    padding-inline: var(--space-1);
    color: var(--muted);
    font-size: var(--text-m);
  }

  .steps {
    overflow-y: auto;
    max-height: 25vh;
    padding: var(--space-2) var(--space-3);
    border: 1px solid var(--line);
    border-radius: var(--radius-l);
  }
</style>
