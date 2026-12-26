<script lang="ts">
  import type { Snippet } from 'svelte';
  import Icon from '../../components/Icon.svelte';

  /** 設定の項目 1 つ。左に名前と説明、右端に操作する部品。item は、探して見せるときの名前（items.ts の Place）。soon は、まだ使えない項目に付ける印の説明（乗せると出る）。below は、名前と説明の下に置くもの。wide は、その下に幅いっぱいに置くもの（コマンドなど）。 */
  let { label, item = label, detail, soon, below, wide, children }: { label: string; item?: string; detail?: string; soon?: string; below?: Snippet; wide?: Snippet; children?: Snippet } = $props();
</script>

<div class="row" data-item={item}>
  <div class="text">
    <b>{label}</b>
    {#if soon}<span role="img" aria-label={soon} data-tooltip={soon}><Icon name="circle-alert" size={14} /></span>{/if}
    {#if detail}<p>{detail}</p>{/if}
    {@render below?.()}
  </div>
  {#if children}<div class="control">{@render children()}</div>{/if}
  {#if wide}<div class="wide">{@render wide()}</div>{/if}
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

  .wide {
    flex: 1 0 100%;
    min-width: 0;
  }

  /* キーの名前 */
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

  span {
    display: inline-grid;
    color: var(--warn);
    vertical-align: -2px;
  }

  p {
    margin: 2px 0 0;
    color: var(--muted);
    font-size: var(--text-m);
    line-height: 1.5;
  }
</style>
