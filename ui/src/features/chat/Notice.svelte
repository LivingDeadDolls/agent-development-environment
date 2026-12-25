<script lang="ts">
  import { getPlugins, getTranslate } from '../../app/context.ts';
  import Icon from '../../components/Icon.svelte';
  import type { Item } from '../../domain/chat.ts';

  /** 会話の途中に出す知らせ。エージェントからのもの（notice）と、アプリからのもの（note）。 */
  let { item }: { item: Extract<Item, { type: 'notice' | 'note' }> } = $props();
  const t = getTranslate();
  const plugins = getPlugins();
  const agent = (id: string): string => plugins.all.find((plugin) => plugin.id === id)?.name ?? id;
  const title = $derived.by(() => {
    if (item.type === 'notice') return item.title;
    if (item.note === 'unset') return t('chat-note-unset', { name: item.name, value: item.value });
    if (item.note === 'switched') return t('chat-note-switched', { agent: agent(item.name) });
    return t(({ fresh: 'chat-note-fresh', cleared: 'chat-note-cleared', unrecorded: 'chat-note-unrecorded', no_images: 'chat-note-no-images', lost: 'chat-note-lost' } as const)[item.note]);
  });
</script>

<div class={item.type === 'notice' ? item.severity : item.note === 'switched' ? 'info' : 'warning'}>
  <Icon name="circle-alert" size={13} />
  <span data-words>{title}{#if item.type === 'notice' && item.detail}<small>{item.detail}</small>{/if}</span>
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
