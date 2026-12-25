<script lang="ts">
  import { untrack, type Snippet } from 'svelte';
  import { getTranslate } from '../../../app/context.ts';
  import type { Nearby } from '../../../components/nearby.ts';
  import type { Colored, Gap, Line } from '../../../domain/patch.ts';
  import { piecesOf, type ShownRow } from '../../../domain/review.ts';
  import GapRow from './GapRow.svelte';

  /** 差分の行のひとかたまり。見える所の近くに来るまでは、同じ高さの空きだけを置く。 */
  interface Props {
    rows: ShownRow[];
    /** 1 つ目の行の番号（ファイルの中での） */
    from: number;
    /** 1 行の高さ（px） */
    height: number;
    nearby: Nearby;
    /** 今いる行の番号。このかたまりに無ければ null */
    current: number | null;
    /** 隠れている行は、大きすぎて開けない */
    sealed: boolean;
    /** 探している文字（小文字） */
    word: string;
    /** コードの色分け。まだ分からなければ null */
    colors: { old: Map<number, Colored[]>; new: Map<number, Colored[]> } | null;
    /** メモを付けるために選んでいる行（[始まり, 終わり]） */
    picked: [number, number] | null;
    /** 行の番号を押した。left は、左右に並べたときの、左の側 */
    onPick: (event: PointerEvent, row: number, left: boolean) => void;
    onOpen: (gap: Gap, from: number, to: number) => void;
    /** 行の間に入れるもの（メモなど） */
    between: Snippet<[ShownRow]>;
  }
  let { rows, from, height, nearby, current, sealed, word, colors, picked, onPick, onOpen, between }: Props = $props();
  const t = getTranslate();
  let near = $state(false);
  let el = $state<HTMLElement>();
  /** 描いたときの高さ。折り返した行があると、行の数からは分からない */
  let measured = $state(0);
  // 書いている途中の欄は、見えなくなっても消さない
  const drawn = $derived(near || current !== null || rows.some(({ type }) => type === 'write'));
  /** マウスを乗せている行。left は、左右に並べたときの、左の側 */
  let over = $state.raw<{ row: number; left: boolean } | null>(null);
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

  const coloredOf = (line: Line) => (line.new === null ? colors?.old.get(line.old!) : colors?.new.get(line.new));
  const isPicked = (row: number) => !!picked && picked[0] <= row && row <= picked[1];
  function placeOf({ target }: Event): { row: number; left: boolean } | null {
    const row = (target as Element).closest<HTMLElement>('.row');
    return row ? { row: Number(row.dataset.row), left: !!(target as Element).closest('.left') } : null;
  }
  function onpointerdown(event: PointerEvent) {
    const at = (event.target as Element).closest('.number') && placeOf(event);
    if (at) onPick(event, at.row, at.left);
  }
</script>

{#snippet code(line: Line, part: [number, number] | null)}
  <span class="sign" aria-hidden="true">{SIGNS[line.kind]}</span><span class="text"
    >{#if part || word || colors}{#each piecesOf(line.text, part, word, coloredOf(line)) as { text, changed, hit, name }}{#if changed || hit}<mark class={[{ hit }, name]}>{text}</mark>{:else if name}<span class={name}>{text}</span>{:else}{text}{/if}{/each}{:else}{line.text}{/if}{#if line.open}<span class="end" data-tooltip={t('diff-no-newline')}>⏎</span>{/if}</span
  >
{/snippet}
{#snippet number(line: number | null | undefined, row: number, left: boolean, first = true)}
  <span class="number"
    >{#if first && over?.row === row && over.left === left && !picked}<span class="plus" data-tooltip={t('note-add')}>+</span>{/if}{line ?? ''}</span
  >
{/snippet}
{#snippet half(line: Line | null, part: [number, number] | null, side: 'left' | 'right', row: number)}
  <span class={['half', side, line?.kind ?? 'none']}>
    {#if line}{@render number(side === 'left' ? line.old : line.new, row, side === 'left')}{@render code(line, part)}{:else}<span class="number"></span>{/if}
  </span>
{/snippet}

<!-- メモは、Enter でも付けられる（DiffPane） -->
<div bind:this={el} data-hold data-part role="presentation" style:height={drawn ? undefined : `${measured || rows.length * height}px`} {onpointerdown} onpointerover={(event) => (over = placeOf(event))} onpointerleave={() => (over = null)}>
  {#if drawn}
    {#each rows as row, i (row.type === 'write' ? 'write' : row.type === 'note' ? `note ${row.note.id}` : row.type === 'conflict' ? `conflict ${row.conflict.line}` : from + i)}
      {#if row.type === 'note' || row.type === 'write' || row.type === 'conflict'}
        {@render between(row)}
      {:else if row.type === 'gap'}
        <GapRow gap={row.gap} row={from + i} {sealed} {onOpen} />
      {:else if row.type === 'line'}
        <div class={['row', row.line.kind, { current: current === from + i, picked: isPicked(from + i) }]} data-row={from + i}>
          {@render number(row.line.old, from + i, false)}{@render number(row.line.new, from + i, false, false)}{@render code(row.line, row.part)}
        </div>
      {:else}
        <div class={['row', 'pair', { current: current === from + i, picked: isPicked(from + i) }]} data-row={from + i}>
          {@render half(row.pair.left, row.left, 'left', from + i)}{@render half(row.pair.right, row.right, 'right', from + i)}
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
    position: relative;
    flex: none;
    box-sizing: border-box;
    width: calc(var(--digits) * 1ch + var(--space-3));
    padding-inline-end: var(--space-2);
    color: var(--muted);
    font-variant-numeric: tabular-nums;
    text-align: end;
    user-select: none;
  }

  .number:not(:empty) {
    cursor: pointer;
  }

  .plus {
    position: absolute;
    inset-block: 1px;
    inset-inline-start: 2px;
    display: grid;
    place-items: center;
    width: 16px;
    border-radius: var(--radius-s);
    background: var(--accent);
    color: var(--on-accent);
    font-weight: 600;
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

  .picked,
  .picked .half {
    background: color-mix(in srgb, var(--accent) 22%, transparent);
  }

  /* 「次の変更箇所」で来た行 */
  .current {
    box-shadow: inset 2px 0 var(--focus);
  }

  .hit,
  .row .hit {
    background: var(--match);
    /* 足した行の色と近いので、囲んで見分ける */
    box-shadow: 0 0 0 1px var(--match-current);
  }

  .current .hit {
    background: var(--match-current);
  }
</style>
