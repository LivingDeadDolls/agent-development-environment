<script lang="ts">
  import { tick } from 'svelte';
  import { getTranslate } from '../../../app/context.ts';
  import ContextMenu from '../../../components/ContextMenu.svelte';
  import type { MenuItem } from '../../../components/MenuList.svelte';
  import SearchField from '../../../components/SearchField.svelte';
  import VirtualRows from '../../../components/VirtualRows.svelte';
  import { addColumn, addRow, applied, parseTable, removeColumn, removeRow, separatorOf, setCell, shownRows, type Change } from '../../../domain/table.ts';
  import type { ViewProps } from './props.ts';
  import TableCell from './TableCell.svelte';

  /** CSV・TSV を、表で見て直す。1 行目は見出し。直すと、元の文字の、そのセルの所だけが変わる。並べ替えと絞り込みは、見え方だけ。 */
  let { file, focused }: ViewProps = $props();
  const t = getTranslate();
  /** 1 行の高さ（px） */
  const HEIGHT = 26;
  /** これより大きければ、見るだけにする（直すたびに、全体を読み直すため） */
  const MOST = 1 << 20;
  /** 列の幅を決めるために見る行の数と、幅の範囲（文字の数） */
  const [SAMPLE, NARROW, WIDE] = [200, 6, 40];
  /** 元に戻せる回数 */
  const BACK = 100;

  const text = $derived((void file.changes, file.text));
  const separator = $derived(separatorOf(file.path, text));
  const rows = $derived(parseTable(text, separator));
  const locked = $derived(!!file.document?.locked || text.length > MOST);
  let filter = $state('');
  let sort = $state<{ column: number; down: boolean } | null>(null);
  const shown = $derived(shownRows(rows, filter, sort));
  const columns = $derived(rows.slice(0, SAMPLE).reduce((most, row) => Math.max(most, row.length), 0));
  /** 列の幅（文字の数）。全角は 2 つ分 */
  const widths = $derived(
    Array.from({ length: columns }, (_, column) => {
      const wide = (value = '') => Math.max(...value.split('\n').map((line) => [...line].reduce((all, c) => all + (c > '\u2e7f' ? 2 : 1), 0)));
      return Math.max(NARROW, Math.min(WIDE, ...[rows.slice(0, SAMPLE).reduce((most, row) => Math.max(most, wide(row[column]?.text)), 0)])) + 3;
    }),
  );
  const template = $derived(`56px ${widths.map((width) => `${width}ch`).join(' ')}`);

  /** 選んでいるセル（row は rows の番号）と、直しているか。first は、打ち始めた文字 */
  let at = $state({ row: 0, column: 0 });
  let editing = $state<{ first: string | null } | null>(null);
  let list = $state<ReturnType<typeof VirtualRows>>();
  const past: string[] = [];
  $effect(() => {
    if (focused && !editing) list?.focus();
  });

  function change(...changes: Change[]) {
    past.push(text);
    if (past.length > BACK) past.shift();
    file.edit(applied(text, changes));
  }
  async function move(down: number, right: number) {
    // 見出しの行は、いつも一番上にある
    const order = [0, ...shown];
    const next = order[Math.max(0, Math.min(order.length - 1, order.indexOf(at.row) + down))] ?? 0;
    at = { row: next, column: Math.max(0, Math.min(columns - 1, at.column + right)) };
    await tick();
    if (next) list?.reveal(shown.indexOf(next));
  }
  function edit(first: string | null = null) {
    if (!locked && rows[at.row]) editing = { first };
  }
  /** 直し終えた。value が null なら、やめた */
  async function done(value: string | null, down = 0, right = 0) {
    const { row, column } = at;
    editing = null;
    if (value !== null && value !== (rows[row][column]?.text ?? '')) change(setCell(rows, row, column, value, separator));
    await move(down, right);
    list?.focus();
  }
  function onkeydown(event: KeyboardEvent) {
    if (editing) return;
    const { key, metaKey, ctrlKey, altKey, shiftKey } = event;
    if (metaKey && key === 'z' && !shiftKey) {
      const before = past.pop();
      if (before !== undefined) file.edit(before);
    } else if (metaKey || ctrlKey || altKey) return;
    else if (key === 'Backspace' || key === 'Delete') {
      if (!locked && rows[at.row]?.[at.column]?.text) change(setCell(rows, at.row, at.column, '', separator));
    } else if (key === 'Enter' || key === 'F2') edit();
    else if (key === 'Tab') void move(0, shiftKey ? -1 : 1);
    else if (key.startsWith('Arrow')) void move({ ArrowDown: 1, ArrowUp: -1 }[key] ?? 0, { ArrowRight: 1, ArrowLeft: -1 }[key] ?? 0);
    else if (key === 'PageDown' || key === 'PageUp') void move((list?.page() ?? 1) * (key === 'PageDown' ? 1 : -1), 0);
    // 打ち始めると、中身を入れ替える。日本語の変換は、欄を開いてから始まる
    else if (key.length === 1 || event.keyCode === 229) return edit(event.keyCode === 229 ? '' : key);
    else return;
    event.preventDefault();
  }

  const press = (row: number, column: number, twice: boolean) => {
    at = { row, column };
    if (twice) edit();
    else list?.focus();
  };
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
    if (cell && !locked) at = { row: Number(cell.dataset.row), column: Number(cell.dataset.column) };
    else event.stopPropagation();
    if (!cell || locked) event.preventDefault();
  }
</script>

<div class="table">
  <div class="tools">
    <SearchField label={t('table-filter')} bind:value={filter} />
    <span role="status">{filter ? t('table-found', { count: shown.length, all: Math.max(0, rows.length - 1) }) : t('table-rows', { count: Math.max(0, rows.length - 1) })}{#if locked && text.length > MOST} ・ {t('table-large')}{/if}</span>
  </div>
  <ContextMenu label={t('table-menu')} items={menu}>
    <VirtualRows
      bind:this={list}
      rows={shown}
      height={HEIGHT}
      headHeight={HEIGHT}
      role="grid"
      tabindex={0}
      aria-label={file.path}
      aria-rowcount={rows.length}
      aria-colcount={columns}
      style="--columns: {template}"
      {onkeydown}
      {oncontextmenu}
    >
      {#snippet head()}
        <div class="row head" role="row">
          <span class="number"></span>
          {#each widths as _, column (column)}
            <TableCell
              text={rows[0]?.[column]?.text ?? ''}
              row={0}
              {column}
              selected={at.row === 0 && at.column === column}
              editing={at.row === 0 && at.column === column ? editing : null}
              sorted={sort?.column === column ? (sort.down ? 'down' : 'up') : null}
              onSort={() => (sort = sort?.column !== column ? { column, down: false } : sort.down ? null : { column, down: true })}
              onPress={press}
              onDone={done}
            />
          {/each}
        </div>
      {/snippet}
      {#snippet row(row: number)}
        <div class="row" role="row" aria-rowindex={row + 1}>
          <span class="number" role="rowheader">{row}</span>
          {#each widths as _, column (column)}
            <TableCell text={rows[row]?.[column]?.text ?? ''} {row} {column} selected={at.row === row && at.column === column} editing={at.row === row && at.column === column ? editing : null} onPress={press} onDone={done} />
          {/each}
        </div>
      {/snippet}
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

  .number {
    padding: 0 var(--space-2);
    color: var(--muted);
    font-size: var(--text-s);
    font-variant-numeric: tabular-nums;
    line-height: 26px;
    text-align: end;
  }
</style>
