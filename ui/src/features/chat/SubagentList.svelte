<script lang="ts">
  import type { Chat } from '../../app/chat.svelte.ts';
  import { getTranslate } from '../../app/context.ts';
  import IconButton from '../../components/IconButton.svelte';
  import type { Numbered, View } from '../../domain/chat.ts';
  import Elapsed from './Elapsed.svelte';
  import Spinner from './Spinner.svelte';

  /** 動いているサブエージェント。押すと中を見られ、1 つずつ止められる。 */
  let { chat, view, onOpen }: { chat: Chat; view: View; onOpen: (one: Numbered) => void } = $props();
  const t = getTranslate();
  const rows = $derived(view.subagents.flatMap((one) => (one.item.type === 'subagent' ? [{ one, item: one.item, title: one.item.title || t('chat-subagent') }] : [])));
</script>

<ul aria-label={t('chat-subagents')}>
  {#each rows as { one, item, title } (one.number)}
    <li>
      <button type="button" tabindex="0" onclick={() => onOpen(one)}>
        <Spinner />
        <span class="title">{title}</span>
        <span class="detail">{[item.detail, item.model].filter(Boolean).join(' · ')}</span>
        <Elapsed since={item.since} />
      </button>
      {#if item.stoppable}<IconButton icon="square" size={12} label={t('chat-subagent-stop', { title })} onclick={() => chat.stopSubagent(one.number)} />{/if}
    </li>
  {/each}
</ul>

<style>
  ul {
    overflow-y: auto;
    flex: none;
    max-height: 20vh;
    margin: 0;
    padding: var(--space-1);
    border: 1px solid var(--line);
    border-radius: var(--radius-l);
    font-size: var(--text-m);
    list-style: none;
  }

  li {
    display: flex;
    gap: var(--space-1);
    align-items: center;
  }

  button {
    display: flex;
    flex: 1;
    gap: var(--space-2);
    align-items: center;
    min-width: 0;
    padding: 3px var(--space-2);
    border-radius: var(--radius-m);
    color: var(--muted);
    text-align: start;
  }

  button:hover {
    background: var(--raised);
  }

  /* 外側に描くと、並びの端で切れる */
  button:focus-visible {
    outline: 2px solid var(--focus);
    outline-offset: -2px;
  }

  .title {
    flex: none;
    overflow: hidden;
    max-width: 50%;
    color: var(--fg);
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .detail {
    flex: 1;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
</style>
