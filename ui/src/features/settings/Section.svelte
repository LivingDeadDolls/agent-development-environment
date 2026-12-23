<script lang="ts">
  import type { Snippet } from 'svelte';

  /** 見出しと、項目の行を区切り線で並べる枠。 */
  let { title, children }: { title?: string; children: Snippet } = $props();
</script>

<section aria-label={title}>
  {#if title}<h4>{title}</h4>{/if}
  <div>{@render children()}</div>
</section>

<style>
  section {
    margin-block-end: var(--space-5);
  }

  h4 {
    margin: 0 0 var(--space-2);
    padding-inline: var(--space-1);
    color: var(--muted);
    font-size: var(--text-m);
    font-weight: 600;
  }

  div {
    overflow: hidden;
    border: 1px solid var(--line);
    border-radius: var(--radius-l);
    background: color-mix(in srgb, var(--bg) 40%, transparent);
  }

  div > :global(* + *) {
    border-block-start: 1px solid var(--line);
  }
</style>
