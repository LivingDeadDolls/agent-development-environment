<script lang="ts">
  import { untrack } from 'svelte';
  import { getTranslate } from '../../../app/context.ts';
  import type { DiffRow, Gap, Line } from '../../../domain/patch.ts';
  import GapRow from './GapRow.svelte';
  import type { Nearby } from './nearby.ts';

  /** 差分の行のひとかたまり。見える所の近くに来るまでは、同じ高さの空きだけを置く。 */
  interface Props {
    rows: DiffRow[];
    /** 1 つ目の行の番号（ファイルの中での） */
    from: number;
    /** 1 行の高さ（px） */
    height: number;
    nearby: Nearby;
    /** 今いる行の番号。このかたまりに無ければ null */
    current: number | null;
    /** 隠れている行は、大きすぎて開けない */
    sealed: boolean;
    onOpen: (gap: Gap, from: number, to: number) => void;
  }
  let { rows, from, height, nearby, current, sealed, onOpen }: Props = $props();
  const t = getTranslate();
  let near = $state(false);
  let el = $state<HTMLElement>();
  /** 描いたときの高さ。折り返した行があると、行の数からは分からない */
  let measured = $state(0);
  const drawn = $derived(near || current !== null);
  const SIGNS = { same: ' ', add: '+', remove: '-' };

  $effect(() => {
    if (!el) return;
    const own = el;
    return nearby(own, (on) => {
      if (!on && untrack(() => near)) measured = own.offsetHeight;
      near = on;
    });
  });
  // 中身が変わったら、前の高さは使えない
  $effect(() => {
    void rows;
    untrack(() => (measured = 0));
  });
</script>

{#snippet code(line: Line, part: [number, number] | null)}
  <span class="sign" aria-hidden="true">{SIGNS[line.kind]}</span><span class="text"
    >{#if part}{line.text.slice(0, part[0])}<mark>{line.text.slice(...part)}</mark>{line.text.slice(part[1])}{:else}{line.text}{/if}{#if line.open}<span class="end" data-tooltip={t('diff-no-newline')}>⏎</span>{/if}</span
  >
{/snippet}
{#snippet half(line: Line | null, part: [number, number] | null, side: 'left' | 'right')}
  <span class={['half', side, line?.kind ?? 'none']}>
    <span class="number">{(side === 'left' ? line?.old : line?.new) ?? ''}</span>{#if line}{@render code(line, part)}{/if}
  </span>
{/snippet}

<div bind:this={el} data-hold style:height={drawn ? undefined : `${measured || rows.length * height}px`}>
  {#if drawn}
    {#each rows as row, i (from + i)}
      {#if row.type === 'gap'}
        <GapRow gap={row.gap} row={from + i} {sealed} {onOpen} />
      {:else if row.type === 'line'}
        <div class={['row', row.line.kind, { current: current === from + i }]} data-row={from + i}>
          <span class="number">{row.line.old ?? ''}</span><span class="number">{row.line.new ?? ''}</span>{@render code(row.line, row.part)}
        </div>
      {:else}
        <div class={['row', 'pair', { current: current === from + i }]} data-row={from + i}>
          {@render half(row.pair.left, row.left, 'left')}{@render half(row.pair.right, row.right, 'right')}
        </div>
      {/if}
    {/each}
  {/if}
</div>

<style>
  .row {
    display: flex;
    min-width: 100%;
    line-height: var(--row);
  }

  .number {
    flex: none;
    box-sizing: border-box;
    width: calc(var(--digits) * 1ch + var(--space-3));
    padding-inline-end: var(--space-2);
    color: var(--muted);
    font-variant-numeric: tabular-nums;
    text-align: end;
    user-select: none;
  }

  .sign {
    flex: none;
    width: 2ch;
    color: var(--muted);
    text-align: center;
    user-select: none;
  }

  .text {
    flex: 1;
    min-width: 0;
    min-height: var(--row);
    padding-inline-end: var(--space-2);
    tab-size: 4;
    white-space: pre;
  }

  /* 折り返すときと、左右に並べるとき */
  :global(.wrapped) .text {
    /* 字下げの後の長い語を、丸ごと次の行に送らない */
    word-break: break-all;
    white-space: pre-wrap;
  }

  .half {
    display: flex;
    flex: 1 1 0;
    min-width: 0;
  }

  .right {
    border-inline-start: 1px solid var(--line);
  }

  .none {
    background: color-mix(in srgb, var(--raised) 40%, transparent);
  }

  .add {
    background: color-mix(in srgb, var(--added) 13%, transparent);
  }

  .remove {
    background: color-mix(in srgb, var(--deleted) 12%, transparent);
  }

  mark {
    border-radius: var(--radius-s);
    background: color-mix(in srgb, var(--added) 32%, transparent);
    color: inherit;
  }

  .remove mark {
    background: color-mix(in srgb, var(--deleted) 32%, transparent);
  }

  .add .sign {
    color: var(--added);
  }

  .remove .sign {
    color: var(--deleted);
  }

  .end {
    margin-inline-start: 2px;
    color: var(--muted);
    user-select: none;
  }

  /* 「次の変更箇所」で来た行 */
  .current {
    box-shadow: inset 2px 0 var(--focus);
  }
</style>
