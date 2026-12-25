<script lang="ts">
  import type { Entry } from '../../app/chat.svelte.ts';
  import { getTranslate } from '../../app/context.ts';
  import { titleOf } from '../../domain/chat.ts';
  import Spinner from './Spinner.svelte';

  /** 往復が終わった後も続いている道具。止めるのは、入力欄の停止で、まとめて。 */
  let { entries }: { entries: Entry[] } = $props();
  const t = getTranslate();
</script>

<ul aria-label={t('chat-background')}>
  {#each entries as { number, item } (number)}
    {#if item.type === 'tool'}<li><Spinner /><span>{titleOf(item.title) || item.kind}</span></li>{/if}
  {/each}
</ul>

<style>
  ul {
    overflow-y: auto;
    flex: none;
    max-height: 15vh;
    margin: 0;
    padding: var(--space-1) var(--space-3);
    border: 1px solid var(--line);
    border-radius: var(--radius-l);
    color: var(--muted);
    font-size: var(--text-m);
    list-style: none;
  }

  li {
    display: flex;
    gap: var(--space-2);
    align-items: center;
    padding-block: 3px;
  }

  span {
    overflow: hidden;
    font-family: ui-monospace, Menlo, monospace;
    font-size: var(--text-s);
    text-overflow: ellipsis;
    white-space: nowrap;
  }
</style>
