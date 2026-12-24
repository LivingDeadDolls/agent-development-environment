<script lang="ts">
  import type { Snippet } from 'svelte';

  /** 設定の項目 1 つ。左に名前と説明、右端に操作する部品。 */
  let { label, detail, children }: { label: string; detail?: string; children: Snippet } = $props();
</script>

<div class="row">
  <div class="text">
    <b>{label}</b>
    {#if detail}<p>{detail}</p>{/if}
  </div>
  <div class="control">{@render children()}</div>
</div>

<style>
  .row {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-2) var(--space-4);
    align-items: center;
    padding: var(--space-3) var(--space-4);
  }

  .text {
    flex: 1 1 96px;
    min-width: 0;
    overflow-wrap: anywhere;
  }

  .control {
    display: flex;
    flex: none;
    align-items: center;
    max-width: 100%;
  }

  /* キーの名前と、打ち込むコマンド */
  .control :global(kbd) {
    padding: 2px var(--space-2);
    border: 1px solid var(--line);
    border-radius: var(--radius-s);
    background: var(--raised);
    font: inherit;
    font-size: var(--text-m);
  }

  b {
    font-weight: 600;
  }

  p {
    margin: 2px 0 0;
    color: var(--muted);
    font-size: var(--text-m);
    line-height: 1.5;
  }
</style>
