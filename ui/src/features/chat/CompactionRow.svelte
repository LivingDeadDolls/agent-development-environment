<script lang="ts">
  import { getHost, getTranslate } from '../../app/context.ts';
  import Icon from '../../components/Icon.svelte';
  import Markdown from '../../components/Markdown.svelte';
  import { isOver, type Compaction } from '../../domain/chat.ts';
  import Spinner from './Spinner.svelte';

  /** 会話の圧縮。押すと、要約した中身が開く。alive は、エージェントが動いているか。 */
  let { compaction, alive, openLink }: { compaction: Compaction; alive: boolean; openLink: (href: string) => void } = $props();
  const t = getTranslate();
  const host = getHost();
  let open = $state(false);
  const { progress, summary, error, before, after } = $derived(compaction);
  /** トークンの数。千の単位で、1 より小さくはしない */
  const short = (tokens: number) => Math.max(1, Math.round(tokens / 1000));
  const text = $derived.by(() => {
    if (progress === 'failed') return t('chat-compact-failed');
    if (progress === 'cancelled') return t('chat-compact-cancelled');
    if (!isOver(progress)) return t('chat-compacting');
    return before && after ? t('chat-compacted-size', { before: short(before), after: short(after) }) : t('chat-compacted');
  });
</script>

<div class="line">
  <button type="button" tabindex="0" aria-expanded={summary ? open : undefined} disabled={!summary} onclick={() => (open = !open)}>
    <Icon name="collapse" size={13} />
    <span>{text}</span>
    {#if !isOver(progress) && alive}<Spinner />{/if}
  </button>
</div>
{#if error}<p>{error}</p>{/if}
{#if open}<div class="summary"><Markdown text={summary} copy={t('chat-copy')} onLink={openLink} onCopy={host.copy} /></div>{/if}

<style>
  /* 前後を分ける線の真ん中に置く。ここより前は、エージェントは要約だけを覚えている */
  .line {
    display: flex;
    gap: var(--space-3);
    align-items: center;
  }

  .line::before,
  .line::after {
    flex: 1;
    border-block-start: 1px solid var(--line);
    content: '';
  }

  button {
    display: flex;
    gap: var(--space-2);
    align-items: center;
    padding: 2px var(--space-1);
    border-radius: var(--radius-s);
    color: var(--muted);
    font-size: var(--text-s);
  }

  button:disabled {
    opacity: 1;
  }

  button:focus-visible {
    outline: 2px solid var(--focus);
    outline-offset: -2px;
  }

  button:hover:enabled {
    color: var(--fg);
  }

  p {
    margin: var(--space-1) 0 0;
    color: var(--muted);
    font-size: var(--text-s);
    text-align: center;
    user-select: text;
  }

  .summary {
    overflow-y: auto;
    max-height: 50vh;
    margin-block-start: var(--space-2);
    padding: var(--space-2) var(--space-3);
    border: 1px solid var(--line);
    border-radius: var(--radius-m);
    font-size: var(--text-m);
  }
</style>
