<script lang="ts">
  import { getTranslate } from '../../app/context.ts';
  import Icon from '../../components/Icon.svelte';
  import type { Item } from '../../domain/chat.ts';

  /** 会話の途中に出す知らせ。エージェントからのもの（notice）と、アプリからのもの（note）。 */
  let { item }: { item: Extract<Item, { type: 'notice' | 'note' }> } = $props();
  const t = getTranslate();
  const title = $derived(item.type === 'notice' ? item.title : item.note === 'fresh' ? t('chat-note-fresh') : item.note === 'cleared' ? t('chat-note-cleared') : item.note === 'unrecorded' ? t('chat-note-unrecorded') : t('chat-note-unset', { name: item.name, value: item.value }));
</script>

<div class={item.type === 'notice' ? item.severity : 'warning'}>
  <Icon name="circle-alert" size={13} />
  <span>{title}{#if item.type === 'notice' && item.detail}<small>{item.detail}</small>{/if}</span>
</div>

<style>
  div {
    display: flex;
    gap: var(--space-2);
    align-items: flex-start;
    padding: 6px var(--space-3);
    border: 1px solid var(--line);
    border-radius: var(--radius-m);
    font-size: var(--text-m);
    line-height: 1.6;
    overflow-wrap: anywhere;
    user-select: text;
  }

  div > :global(svg) {
    flex: none;
    margin-block-start: 3px;
    color: var(--muted);
  }

  .warning > :global(svg) {
    color: var(--warn);
  }

  .error > :global(svg) {
    color: var(--err);
  }

  small {
    display: block;
    color: var(--muted);
    font-size: var(--text-s);
    white-space: pre-wrap;
  }
</style>
