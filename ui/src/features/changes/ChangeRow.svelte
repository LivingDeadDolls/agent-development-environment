<script lang="ts">
  import { on } from 'svelte/events';
  import { areaLabel, kindLabel } from '../../app/change-label.ts';
  import { getTranslate } from '../../app/context.ts';
  import ChangeMark from '../../components/ChangeMark.svelte';
  import FileCounts from '../../components/FileCounts.svelte';
  import Icon from '../../components/Icon.svelte';
  import IconButton from '../../components/IconButton.svelte';
  import type { ChangeRow } from '../../domain/changes.ts';
  import { shownName } from '../../domain/files.ts';

  /** 変更の一覧の 1 行（置き場所の見出し・フォルダ・ファイル）。ステージと破棄のボタンは、乗せたときに出す。 */
  interface Props {
    id: string;
    row: ChangeRow;
    index: number;
    current: boolean;
    selected: boolean;
    /** ほかの操作の途中 */
    disabled: boolean;
    onpress: (event: MouseEvent) => void;
    onStage: () => void;
    onDiscard: () => void;
  }
  let { id, row, index, current, selected, disabled, onpress, onStage, onDiscard }: Props = $props();
  const t = getTranslate();
  const { area } = $derived(row);
  const name = $derived(row.type === 'group' ? areaLabel(t, area) : shownName(row.name));
  const kind = $derived(row.type === 'file' ? kindLabel(t, row.file) : '');
  const staged = $derived(area === 'staged');
  const depth = $derived(row.type === 'group' ? 0 : row.depth);
</script>

<!-- onclick で受けない理由は、features/files/FileRow.svelte と同じ -->
<div
  {id}
  class={['row', row.type, { current, selected }]}
  role="treeitem"
  aria-level={row.type === 'group' ? 1 : row.depth + 2}
  aria-expanded={row.type === 'file' ? undefined : row.open}
  aria-selected={selected}
  aria-label={row.type === 'file' ? `${name} ${kind}` : name}
  data-row={index}
  style:--depth={depth}
  {@attach (el: HTMLElement) => on(el, 'click', (event) => onpress(event))}
>
  {#if row.type === 'file'}
    <ChangeMark {area} kind={row.file.kind} label={kind} />
    <span class={['name', row.file.kind]} data-tooltip={row.file.old ? kind : name}>{name}</span>
    <span class="place" data-tooltip={row.folder}>{row.folder}</span>
  {:else}
    <span class={['icon', { open: row.open }]}><Icon name="chevron-right" size={12} /></span>
    <span class="name">{name}</span>
    {#if row.type === 'group'}<span class="count">{row.count}</span>{/if}
  {/if}
  <!-- ボタンを押しても、行を押したことにしない -->
  <span class="end" role="presentation" onclick={(event) => event.stopPropagation()}>
    {#if row.type === 'file'}<span class="counts"><FileCounts added={row.file.added} deleted={row.file.deleted} /></span>{/if}
    <span class="tools">
      {#if area === 'unstaged' || area === 'untracked'}
        {#if row.type !== 'file' || !row.file.submodule}<IconButton icon="undo" label={row.type === 'group' ? t('change-discard-all') : t('change-discard-one', { file: name })} {disabled} onclick={onDiscard} />{/if}
        <IconButton icon="plus" label={row.type === 'group' ? t('change-stage-all') : t('change-stage-one', { file: name })} {disabled} onclick={onStage} />
      {:else if area === 'conflicted' && row.type === 'file'}
        <IconButton icon="check" label={t('change-resolve-one', { file: name })} {disabled} onclick={onStage} />
      {:else if staged}
        <IconButton icon="minus" label={row.type === 'group' ? t('change-unstage-all') : t('change-unstage-one', { file: name })} {disabled} onclick={onStage} />
      {/if}
    </span>
  </span>
</div>

<style>
  .row {
    display: flex;
    gap: var(--space-1);
    align-items: center;
    box-sizing: border-box;
    /* ChangeList の HEIGHT と同じ */
    height: 24px;
    padding-inline: calc(var(--space-2) + var(--depth) * 12px) var(--space-1);
    font-size: var(--text-m);
  }

  .group {
    color: var(--muted);
    font-size: var(--text-s);
    font-weight: 600;
  }

  .row:hover {
    background: color-mix(in srgb, var(--raised) 50%, transparent);
  }

  .selected,
  .selected:hover {
    background: var(--raised);
  }

  /* 一覧がキーボードの相手のとき */
  :global([role='tree']:focus) .current {
    outline: 1px solid var(--focus);
    outline-offset: -1px;
  }

  .icon {
    display: grid;
    flex: none;
    place-items: center;
    width: 12px;
    color: var(--muted);
    transition: rotate 150ms;
  }

  .open {
    rotate: 90deg;
  }

  .name {
    overflow: hidden;
    flex: 0 1 auto;
    min-width: 48px;
    text-overflow: ellipsis;
    /* 名前の中の、続いた空白も見せる */
    white-space: pre;
  }

  .group .name {
    min-width: 0;
  }

  .name.deleted {
    text-decoration: line-through;
  }

  /* 長いパスは、終わりの（ファイルに近い）ほうが見えるように。右から左に並べて前を切り、文字は、前後に足した印（LRM）で、左から読ませる。
     WebKit では、unicode-bidi: plaintext だと後ろが切れ、<bdi> で包むと「…」が文字に重なる */
  .place {
    overflow: hidden;
    flex: 1 1 0;
    color: var(--muted);
    font-size: var(--text-s);
    direction: rtl;
    text-align: end;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .place::before,
  .place::after {
    content: '\200e';
  }

  .count {
    padding-inline: 6px;
    border-radius: var(--radius-l);
    background: var(--raised);
    font-weight: normal;
  }

  /* 数とボタンを、同じ所に重ねる。乗せている間は、ボタンを見せる */
  .end {
    display: grid;
    flex: none;
    align-items: center;
    justify-items: end;
    margin-inline-start: auto;
  }

  .end > span {
    display: flex;
    grid-area: 1 / 1;
  }

  .counts {
    padding-inline-end: var(--space-1);
  }

  /* 見えなくても、読み上げからは押せるように、消さない */
  .row:not(:hover) .tools,
  .row:hover .counts {
    opacity: 0;
  }
</style>
