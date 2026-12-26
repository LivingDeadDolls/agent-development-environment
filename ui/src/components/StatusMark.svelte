<script lang="ts">
  import type { Status } from '../domain/layout.ts';
  import Icon from './Icon.svelte';
  import Spinner from './Spinner.svelte';

  /** プログラムの状態の印。label は読み上げの名前。乗せると、detail（プログラムが付けた説明）も出る。大きさは、並べて使うアイコンと同じ。作業中は、いつも回る輪。ほかが点か記号かは、設定で決まる（App.svelte が html に付ける symbols）。 */
  let { status, label, detail = null, size = 13 }: { status: Status; label: string; detail?: string | null; size?: number } = $props();
  const SYMBOLS = { working: null, blocked: 'circle-alert', done: 'circle-check', error: 'circle-x' } as const;
  const symbol = $derived(SYMBOLS[status]);
  /** 回る輪は、どこでも 12px */
  const box = $derived(symbol ? size : Math.max(size, 12));
</script>

<!-- 変わったら作り直す: 出ている説明（Tooltip）が、前のまま残らないように -->
{#key `${status} ${detail}`}
  <span class={status} role="img" aria-label={label} data-tooltip={detail ? `${label}: ${detail}` : label} style:width="{box}px" style:height="{box}px">{#if symbol}<Icon name={symbol} {size} />{:else}<Spinner />{/if}</span>
{/key}

<style>
  span {
    display: grid;
    flex: none;
    place-items: center;
  }

  span:not(.working)::before {
    box-sizing: border-box;
    width: 9px;
    height: 9px;
    border-radius: 50%;
    background: currentcolor;
    content: '';
  }

  /* 小さくても形が分かるように、太くする */
  span > :global(svg) {
    display: none;
    stroke-width: 2.6;
  }

  :global(html.symbols) span > :global(svg) {
    display: block;
  }

  :global(html.symbols) span::before {
    content: none;
  }

  .blocked {
    color: var(--warn);
  }

  .done {
    color: var(--done);
  }

  .error {
    color: var(--err);
  }
</style>
