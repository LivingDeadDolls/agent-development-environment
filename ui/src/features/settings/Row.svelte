<script lang="ts">
  import type { Snippet } from 'svelte';

  /** 設定の項目 1 つ。左に名前（と小さな印）と説明、右端に操作する部品。 */
  let { label, detail, tag, children }: { label: string; detail?: string; tag?: string; children: Snippet } = $props();
</script>

<div class="row">
  <div class="text">
    <b>{label}</b>{#if tag}<small>{tag}</small>{/if}
    {#if detail}<p>{detail}</p>{/if}
  </div>
  <div class="control">{@render children()}</div>
</div>

<style>
  .row {
    display: flex;
    gap: var(--space-4);
    align-items: center;
    padding: var(--space-3) var(--space-4);
  }

  .text {
    flex: 1;
    min-width: 0;
  }

  .control {
    display: flex;
    flex: none;
    align-items: center;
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

  small {
    margin-inline-start: var(--space-2);
    padding: 1px 6px;
    border-radius: var(--radius-s);
    background: var(--raised);
    color: var(--muted);
    font-size: var(--text-xs);
  }

  p {
    margin: 2px 0 0;
    color: var(--muted);
    font-size: var(--text-m);
    line-height: 1.5;
  }
</style>
