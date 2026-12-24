<script lang="ts">
  import type { Status } from '../domain/layout.ts';
  import Icon from './Icon.svelte';

  /** プログラムの状態の印。label は読み上げの名前。乗せると、detail（プログラムが付けた説明）も出る。大きさは、並べて使うアイコンと同じ。点か記号かは、設定で決まる（App.svelte が html に付ける symbols）。 */
  let { status, label, detail = null, size = 13 }: { status: Status; label: string; detail?: string | null; size?: number } = $props();
  const SYMBOLS = { working: null, blocked: 'circle-alert', done: 'circle-check', error: 'circle-x' } as const;
  const symbol = $derived(SYMBOLS[status]);
</script>

<!-- 変わったら作り直す: 出ている説明（Tooltip）が、前のまま残らないように -->
{#key `${status} ${detail}`}
  <span class={status} role="img" aria-label={label} data-tooltip={detail ? `${label}: ${detail}` : label} style:width="{size}px" style:height="{size}px">{#if symbol}<Icon name={symbol} {size} />{/if}</span>
{/key}

<style>
  span {
    display: grid;
    flex: none;
    place-items: center;
  }

  span::before {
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

  :global(html.symbols) span:not(.working)::before {
    content: none;
  }

  .working::before {
    border: 2px solid var(--muted);
    border-block-start-color: transparent;
    background: none;
    animation: turn 1s linear infinite;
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

  @keyframes turn {
    to {
      rotate: 1turn;
    }
  }
</style>
