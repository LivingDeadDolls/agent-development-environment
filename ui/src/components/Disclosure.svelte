<script lang="ts">
  import type { Snippet } from 'svelte';
  import Icon from './Icon.svelte';

  /** ふだんは隠しておく項目。見出しを押すと、その下に出る。 */
  let { label, open = $bindable(false), children }: { label: string; open?: boolean; children: Snippet } = $props();
</script>

<!-- tabindex: 書かないと、WebKit は Tab でボタンに止まらない -->
<button type="button" tabindex="0" aria-expanded={open} onclick={() => (open = !open)}><Icon name={open ? 'chevron-down' : 'chevron-right'} size={12} />{label}</button>
{#if open}{@render children()}{/if}

<style>
  button {
    display: flex;
    gap: var(--space-1);
    align-items: center;
    align-self: flex-start;
    border-radius: var(--radius-s);
    color: var(--muted);
    font-size: var(--text-m);
  }

  button:hover {
    color: var(--fg);
  }

  button:focus-visible {
    outline: 2px solid var(--focus);
    outline-offset: 2px;
  }
</style>
