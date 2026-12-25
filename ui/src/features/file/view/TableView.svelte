<script lang="ts">
  import { tick, untrack } from 'svelte';
  import { getHost, getTranslate } from '../../../app/context.ts';
  import CellField from '../../../components/CellField.svelte';
  import ContextMenu from '../../../components/ContextMenu.svelte';
  import type { MenuItem } from '../../../components/MenuList.svelte';
  import SearchField from '../../../components/SearchField.svelte';
  import VirtualRows from '../../../components/VirtualRows.svelte';
  import { addColumn, addRow, applied, parseTable, removeColumn, removeRow, separatorOf, setCell, shownRows, type Change } from '../../../domain/table.ts';
  import type { ViewProps } from './props.ts';
  import { Steps } from './steps.ts';
  import TableCell from './TableCell.svelte';
  import { takeFocus } from './take-focus.svelte.ts';

  /**
   * CSV・TSV を、表で見て直す。1 行目は見出し。並べ替えと絞り込みは、見え方だけ。
   * 打つたびに、元の文字の、そのセルの所だけを書き換える。保存・閉じる・外での書き換えは、文字を直すときと同じ扱いになる。
   */
  let { file, focused }: ViewProps = $props();
  const t = getTranslate();
  const { copy } = getHost();
  /** 1 行の高さ（px） */
  const HEIGHT = 26;
  /** これより大きければ、見るだけにする（打つたびに、全体を読み直すため） */
  const MOST = 1 << 20;
  /** 描く列の数。何千もあると、画面が固まる */
  const COLUMNS = 200;
  /** 列の幅を決めるために見る行の数と、幅の範囲（文字の数） */
  const [SAMPLE, NARROW, WIDE] = [200, 6, 40];

  const text = $derived((void file.changes, file.text));
  // 直している間に、見出しの中の記号が増えても、区切りは変えない
  const separator = untrack(() => separatorOf(file.path, file.text));
  const rows = $derived(parseTable(text, separator));
  const locked = $derived(!!file.document?.locked || text.length > MOST);
  let filter = $state('');
  let sort = $state<{ column: number; down: boolean } | null>(null);
  /** 直している間の並び。直した行が、絞り込みや並べ替えのせいで、途中で消えたり動いたりしないように */
  let still = $state.raw<{ rows: number[]; filter: string; sort: typeof sort } | null>(null);
  const shown = $derived(still?.filter === filter && still.sort === sort ? still.rows : shownRows(rows, filter, sort));
  const most = $derived(rows.slice(0, SAMPLE).reduce((most, row) => Math.max(most, row.length), 0));
  const columns = $derived(Math.min(COLUMNS, most));
  /** 列の幅（文字の数）。全角は 2 つ分 */
  const widths = $derived(
    Array.from({ length: columns }, (_, column) => {
      const wide = (value = '') => Math.max(...value.split('\n').map((line) => [...line].reduce((all, c) => all + (c > '\u2e7f' ? 2 : 1), 0)));
      return Math.max(NARROW, Math.min(WIDE, ...[rows.slice(0, SAMPLE).reduce((most, row) => Math.max(most, wide(row[column]?.text)), 0)])) + 3;
    }),
  );
  const template = $derived(`56px ${widths.map((width) => `${width}ch`).join(' ')}`);

  /** 選んでいるセル（row は rows の番号） */
  let at = $state({ row: untrack(() => (rows.length > 1 ? 1 : 0)), column: 0 });
  /** 選んでいるセルに打っているもの。null なら、選んでいるだけ */
  let typed = $state<string | null>(null);
  /** 打ち始めてから、もう書き換えたか */
  let wrote = false;
  let field = $state<ReturnType<typeof CellField>>();
  let list = $state<ReturnType<typeof VirtualRows>>();
  const own = $derived(rows[at.row]?.[at.column]?.text ?? '');
  const steps = new Steps();
  takeFocus(
    () => focused,
    () => field?.element(),
  );
  // 絞り込んで、選んでいた行が見えなくなった
  $effect(() => {
    if (at.row && !shown.includes(at.row)) at = { ...at, row: shown[0] ?? 0 };
  });
  // 打っている間に、外のものに替わった（読み直した）
  $effect(() => {
    if (typed !== null && wrote && own !== typed) leave();
  });

  const change = (...changes: Change[]) => file.edit(steps.take(text, applied(text, changes)));
  function undo() {
    const before = steps.back(text);
    if (before !== null) file.edit(before);
  }

  /** セルに打ち始める。 */
  function begin(value: string) {
    if (!locked && rows[at.row]) [still, typed, wrote] = [{ rows: shown, filter, sort }, value, false];
  }
  /** 打つのを終える。書き換えは、もう済んでいる。 */
  function leave() {
    [still, typed] = [null, null];
  }
  function write(value: string) {
    if (typed === null) begin('');
    if (typed === null) return;
    typed = value;
    file.edit(steps.take(text, applied(text, [setCell(rows, at.row, at.column, value, separator)]), wrote));
    wrote = true;
  }
  /** 今の中身から直す。 */
  async function open(all: boolean) {
    begin(own);
    await tick();
    const element = field?.element();
    element?.focus();
    if (all) element?.select();
    else element?.setSelectionRange(own.length, own.length);
  }
  async function move(down: number, right: number) {
    // 見出しの行は、いつも一番上にある
    const order = [0, ...shown];
    const row = order[Math.max(0, Math.min(order.length - 1, order.indexOf(at.row) + down))] ?? 0;
    typed = null;
    // 同じ行の中では、並びを動かさない（直した行が、絞り込みから外れていても、続けて直せる）
    if (row !== at.row) still = null;
    at = { row, column: Math.max(0, Math.min(columns - 1, at.column + right)) };
    await tick();
    field?.element()?.focus();
    field?.element()?.scrollIntoView({ block: 'nearest', inline: 'nearest' });
  }

  function onkeydown(event: KeyboardEvent) {
    // 日本語の変換の途中のキー
    if (event.isComposing || event.keyCode === 229) return;
    const { key, metaKey, ctrlKey, altKey, shiftKey } = event;
    if (key === 'Tab') void move(0, shiftKey ? -1 : 1);
    else if (typed !== null) {
      // ⌥Enter は、セルの中の改行
      if (key === 'Enter' && !altKey) void move(shiftKey ? -1 : 1, 0);
      else if (key === 'Escape') {
        if (wrote) undo();
        leave();
      } else return;
    } else if (metaKey && key === 'z' && !shiftKey) undo();
    else if (metaKey && key === 'c') copy(own);
    else if (metaKey || ctrlKey || altKey) return;
    else if (key === 'Backspace' || key === 'Delete') {
      if (!locked && own) change(setCell(rows, at.row, at.column, '', separator));
    } else if (key === 'Enter' || key === 'F2') void open(false);
    else if (key.startsWith('Arrow')) void move({ ArrowDown: 1, ArrowUp: -1 }[key] ?? 0, { ArrowRight: 1, ArrowLeft: -1 }[key] ?? 0);
    else if (key === 'PageDown' || key === 'PageUp') void move((list?.page() ?? 1) * (key === 'PageDown' ? 1 : -1), 0);
    // ほかは、そのまま入力欄に入る
    else return;
    event.preventDefault();
  }

  function press(row: number, column: number, twice: boolean) {
    leave();
    at = { row, column };
    void tick().then(() => (twice ? open(true) : field?.element()?.focus()));
  }
  const menu = $derived<MenuItem[]>([
    { label: t('table-row-above'), onclick: () => change(addRow(text, rows, Math.max(1, at.row), separator)) },
    { label: t('table-row-below'), onclick: () => change(addRow(text, rows, at.row + 1, separator)) },
    { label: t('table-column-left'), lined: true, onclick: () => change(...addColumn(rows, at.column, separator)) },
    { label: t('table-column-right'), onclick: () => change(...addColumn(rows, at.column + 1, separator)) },
    { label: t('table-row-remove'), lined: true, onclick: () => rows[at.row] && change(removeRow(text, rows, at.row)) },
    { label: t('table-column-remove'), onclick: () => change(...removeColumn(rows, at.column)) },
  ]);
  /** 右クリックした所のセルを選ぶ */
  function oncontextmenu(event: MouseEvent) {
    const cell = (event.target as Element).closest<HTMLElement>('[data-column]');
    leave();
    if (cell && !locked) at = { row: Number(cell.dataset.row), column: Number(cell.dataset.column) };
    else event.stopPropagation();
    if (!cell || locked) event.preventDefault();
  }
</script>

{#snippet over(top: number)}
  <div class="row over" role="presentation" style:top="{top}px">
    <div style:grid-column={at.column + 2}>
      <CellField bind:this={field} value={typed ?? ''} idle={typed === null} readonly={locked} aria-label={[rows[0]?.[at.column]?.text, own].filter(Boolean).join(' ') || t('table-cell')} onInput={write} {onkeydown} onblur={leave} />
    </div>
  </div>
{/snippet}

<div class="table">
  <div class="tools">
    <SearchField label={t('table-filter')} bind:value={filter} />
    <span role="status">{filter ? t('table-found', { count: shown.length, all: Math.max(0, rows.length - 1) }) : t('table-rows', { count: Math.max(0, rows.length - 1) })}{#if most > columns} ・ {t('table-columns', { count: columns })}{/if}{#if locked && text.length > MOST} ・ {t('table-large')}{/if}</span>
  </div>
  <ContextMenu label={t('table-menu')} items={menu}>
    <VirtualRows bind:this={list} rows={shown} height={HEIGHT} headHeight={HEIGHT} role="grid" aria-label={file.path} aria-rowcount={rows.length} aria-colcount={most} style="--columns: {template}" {oncontextmenu}>
      {#snippet head()}
        <div class="row head" role="row">
          <span class="number"></span>
          {#each widths as _, column (column)}
            <TableCell
              text={rows[0]?.[column]?.text ?? ''}
              row={0}
              {column}
              selected={at.row === 0 && at.column === column}
              sorted={sort?.column === column ? (sort.down ? 'down' : 'up') : null}
              onSort={() => (sort = sort?.column !== column ? { column, down: false } : sort.down ? null : { column, down: true })}
              onPress={press}
            />
          {/each}
        </div>
        {#if at.row === 0}{@render over(0)}{/if}
      {/snippet}
      {#snippet row(row: number)}
        <div class="row" role="row" aria-rowindex={row + 1}>
          <span class="number" role="rowheader">{row}</span>
          {#each widths as _, column (column)}
            <TableCell text={rows[row]?.[column]?.text ?? ''} {row} {column} selected={at.row === row && at.column === column} onPress={press} />
          {/each}
        </div>
      {/snippet}
      <!-- 行と一緒に描くと、送って見えなくなったときに、打っている途中の欄ごと消える -->
      {#snippet above()}{#if at.row}{@render over(Math.max(0, shown.indexOf(at.row)) * HEIGHT)}{/if}{/snippet}
    </VirtualRows>
  </ContextMenu>
</div>

<style>
  .table {
    display: flex;
    flex: 1;
    flex-direction: column;
    min-width: 0;
    min-height: 0;
  }

  .tools {
    display: flex;
    gap: var(--space-3);
    align-items: center;
    padding: var(--space-1) var(--space-3);
  }

  .tools > :global(input) {
    max-width: 240px;
  }

  .tools span {
    color: var(--muted);
    font-size: var(--text-s);
  }

  .row {
    display: grid;
    grid-template-columns: var(--columns);
    width: max-content;
    height: 26px;
    border-block-end: 1px solid var(--line);
    font-size: var(--text-m);
  }

  .head {
    background: var(--raised);
  }

  /* 行に付けると、1 文字の幅（ch）が変わって、下の列とずれる */
  .head > :global(*) {
    font-weight: 600;
  }

  .over {
    position: absolute;
    left: 0;
    border: 0;
    pointer-events: none;
  }

  .over > div {
    height: 26px;
  }

  .number {
    padding: 0 var(--space-2);
    color: var(--muted);
    font-size: var(--text-s);
    font-variant-numeric: tabular-nums;
    line-height: 26px;
    text-align: end;
  }
</style>
