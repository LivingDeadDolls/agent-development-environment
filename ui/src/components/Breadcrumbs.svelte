<script lang="ts">
  import Icon from './Icon.svelte';

  /** 今いる所までの道順。最後が今いる所で、その前は押すと移る。label は読み上げの名前。 */
  let { label, steps }: { label: string; steps: { label: string; onclick?: () => void }[] } = $props();
</script>

<nav aria-label={label}>
  <ol>
    {#each steps as step, i (i)}
      <li>
        {#if i}<Icon name="chevron-right" size={12} />{/if}
        {#if step.onclick}
          <!-- tabindex: 書かないと、WebKit は Tab でボタンに止まらない -->
          <button type="button" tabindex="0" onclick={step.onclick}>{step.label}</button>
        {:else}
          <span aria-current="page">{step.label}</span>
        {/if}
      </li>
    {/each}
  </ol>
</nav>

<style>
  ol {
    display: flex;
    margin: 0 0 var(--space-4);
    padding: 0;
    color: var(--muted);
    list-style: none;
    font-size: var(--text-m);
    line-height: 1.5;
  }

  li {
    display: flex;
    flex: none;
    align-items: center;
    min-width: 0;
  }

  /* 長い名前は、今いる所だけを縮める */
  li:last-child {
    flex: 0 1 auto;
  }

  li > :global(svg) {
    flex: none;
    margin-inline: var(--space-1);
  }

  button {
    border-radius: var(--radius-s);
  }

  button:hover {
    color: var(--fg);
    text-decoration: underline;
  }

  button:focus-visible {
    outline: 2px solid var(--focus);
    outline-offset: 2px;
  }

  span {
    overflow: hidden;
    color: var(--fg);
    font-weight: 600;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
</style>
