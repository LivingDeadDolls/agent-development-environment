<script lang="ts">
  import { getTranslate } from '../../app/context.ts';
  import Icon from '../../components/Icon.svelte';
  import type { Step } from '../../domain/chat.ts';
  import Spinner from './Spinner.svelte';

  /** 作業リスト。 */
  let { steps }: { steps: Step[] } = $props();
  const t = getTranslate();
</script>

<ol>
  {#each steps as { text, progress }, i (i)}
    <li class={progress}>
      <span class="mark">{#if progress === 'completed'}<Icon name="check" size={12} />{:else if progress === 'in_progress'}<Spinner />{:else}<i></i>{/if}</span>
      <span data-words>{text}</span>
      {#if progress === 'completed'}<span class="hidden">{t('tab-done')}</span>{/if}
    </li>
  {/each}
</ol>

<style>
  ol {
    display: grid;
    gap: 2px;
    margin: 0;
    padding: 0;
    font-size: var(--text-m);
    list-style: none;
    user-select: text;
  }

  li {
    display: flex;
    gap: var(--space-2);
    align-items: flex-start;
    line-height: 1.6;
    overflow-wrap: anywhere;
  }

  .completed {
    color: var(--muted);
  }

  .mark {
    display: grid;
    flex: none;
    place-items: center;
    width: 13px;
    height: 1.6em;
  }

  i {
    width: 5px;
    height: 5px;
    border: 1px solid var(--muted);
    border-radius: 50%;
  }

  /* 読み上げだけに出す */
  .hidden {
    position: absolute;
    width: 1px;
    clip-path: inset(50%);
  }
</style>
