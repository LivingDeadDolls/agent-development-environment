<script lang="ts">
  import { on } from 'svelte/events';
  import { getTranslate } from '../../../app/context.ts';
  import CellField from '../../../components/CellField.svelte';
  import IconButton from '../../../components/IconButton.svelte';

  /** 表のセル 1 つ。editing の間は、入力欄になる（first は、打ち始めた文字。null なら、今の中身から直す）。 */
  interface Props {
    text: string;
    row: number;
    column: number;
    selected: boolean;
    editing: { first: string | null } | null;
    sorted?: 'up' | 'down' | null;
    /** 見出しのセルだけ */
    onSort?: () => void;
    onPress: (row: number, column: number, twice: boolean) => void;
    /** 直し終えた。value が null なら、やめた。down と right は、次に選ぶセルまで */
    onDone: (value: string | null, down?: number, right?: number) => void;
  }
  let { text, row, column, selected, editing, sorted = null, onSort, onPress, onDone }: Props = $props();
  const t = getTranslate();
</script>

<!-- onclick で受けないのは、files/FileRow.svelte と同じ理由 -->
<div
  class={['cell', { selected }]}
  role={onSort ? 'columnheader' : 'gridcell'}
  tabindex="-1"
  aria-colindex={column + 1}
  aria-selected={selected}
  aria-sort={sorted === 'up' ? 'ascending' : sorted === 'down' ? 'descending' : undefined}
  data-row={row}
  data-column={column}
  {@attach (el: HTMLElement) => on(el, 'click', ({ detail }) => !editing && onPress(row, column, detail === 2))}
>
  {#if editing}
    <CellField value={editing.first ?? text} label={t('table-cell')} select={editing.first === null} {onDone} />
  {:else}
    <span data-tooltip={text}>{text}</span>
    {#if onSort}
      <IconButton icon={sorted === 'down' ? 'arrow-down' : 'arrow-up'} size={11} label={t('table-sort')} aria-pressed={!!sorted} onclick={(event) => (event.stopPropagation(), onSort())} />
    {/if}
  {/if}
</div>

<style>
  .cell {
    display: flex;
    align-items: center;
    box-sizing: border-box;
    min-width: 0;
    height: 26px;
    border-inline-start: 1px solid var(--line);
    outline: none;
  }

  .selected {
    outline: 1px solid var(--focus);
    outline-offset: -1px;
  }

  span {
    flex: 1;
    overflow: hidden;
    padding-inline: var(--space-2);
    text-overflow: ellipsis;
    white-space: pre;
  }

  /* 並べ替えのボタンは、乗せたときと、並べ替えている列だけに出す */
  .cell :global(button[aria-pressed='false']) {
    opacity: 0;
  }

  .cell:hover :global(button),
  .cell :global(button:focus-visible) {
    opacity: 1;
  }
</style>
