<script lang="ts">
  import type { Snippet } from 'svelte';

  /** 見出しと、項目の行を区切り線で並べる枠。tools は、見出しの右に置くもの。 */
  let { title, tools, children }: { title?: string; tools?: Snippet; children: Snippet } = $props();
</script>

<section aria-label={title}>
  {#if title || tools}<header>{#if title}<h4>{title}</h4>{/if}{@render tools?.()}</header>{/if}
  <div>{@render children()}</div>
</section>

<style>
  section {
    margin-block-end: var(--space-5);
  }

  header {
    display: flex;
    gap: var(--space-1);
    align-items: center;
    margin-block-end: var(--space-2);
  }

  /* ボタンがあっても、見出しの高さをほかとそろえる */
  header > :global(button) {
    margin-block: calc(-1 * var(--space-1));
  }

  h4 {
    flex: 1;
    margin: 0;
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
