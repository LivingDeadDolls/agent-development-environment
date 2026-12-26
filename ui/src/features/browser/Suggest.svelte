<script lang="ts">
  import { onMount } from 'svelte';
  import { getPages, getTranslate } from '../../app/context.ts';
  import { shownAddress, suggested, type Visit } from '../../domain/page.ts';

  /** アドレスの欄の下に出す、見たことのあるページの候補。↑↓ で選び、Enter か、押すと開く。 */
  let { tab, typed, onGo }: { tab: string; typed: string; onGo: (url: string) => void } = $props();
  const t = getTranslate();
  const pages = getPages();
  let visits = $state.raw<Visit[]>([]);
  onMount(() => void pages.port.history().then((all) => (visits = all), () => {}));
  const found = $derived(suggested(typed, visits, pages.opened(tab)));
  /** 選んでいるもの。-1 なら、打ったものを開く */
  let at = $state(-1);
  $effect(() => {
    void typed;
    at = -1;
  });

  /** 欄で打ったキー。使ったら true */
  export function key(event: KeyboardEvent): boolean {
    const step = { ArrowDown: 1, ArrowUp: -1 }[event.key];
    if (step && found.length) at = Math.max(-1, Math.min(found.length - 1, at + step));
    else if (event.key === 'Enter' && found[at]) onGo(found[at].url);
    else return false;
    return true;
  }
</script>

{#if found.length}
  <ul role="listbox" aria-label={t('browser-suggestions')} {@attach pages.over}>
    {#each found as { url, title }, i (url)}
      <!-- 押しても、欄からキーボードを奪わない -->
      <!-- svelte-ignore a11y_click_events_have_key_events -->
      <li role="option" aria-selected={i === at} onpointerdown={(event) => event.preventDefault()} onclick={() => onGo(url)}>
        <span>{title || shownAddress(url)}</span>
        {#if title}<small>{shownAddress(url)}</small>{/if}
      </li>
    {/each}
  </ul>
{/if}

<style>
  ul {
    position: absolute;
    inset: calc(100% + 1px) var(--space-2) auto;
    z-index: 2;
    margin: 0;
    padding: var(--space-1) 0;
    border: 1px solid var(--line);
    border-radius: var(--radius-m);
    background: var(--panel);
    box-shadow: var(--shadow-float);
    font-size: var(--text-m);
    list-style: none;
  }

  li {
    display: flex;
    gap: var(--space-2);
    align-items: baseline;
    padding: var(--space-1) var(--space-3);
    white-space: nowrap;
  }

  li:hover,
  [aria-selected='true'] {
    background: var(--raised);
  }

  span,
  small {
    overflow: hidden;
    text-overflow: ellipsis;
  }

  small {
    flex: 1;
    min-width: 0;
    color: var(--muted);
    font-size: var(--text-s);
  }
</style>
