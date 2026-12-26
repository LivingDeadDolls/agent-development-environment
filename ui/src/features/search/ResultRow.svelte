<script lang="ts">
  import { on } from 'svelte/events';
  import { getTranslate } from '../../app/context.ts';
  import FileIcon from '../../components/FileIcon.svelte';
  import Icon from '../../components/Icon.svelte';
  import Marked from '../../components/Marked.svelte';
  import { baseName, folderOf } from '../../domain/document.ts';
  import { shownName } from '../../domain/files.ts';
  import type { ResultRow } from '../../domain/find.ts';

  /** 中身の検索の結果の 1 行。 */
  let { id, row, current, onpress }: { id: string; row: ResultRow; current: boolean; onpress: (event: MouseEvent) => void } = $props();
  const t = getTranslate();
</script>

<!-- onclick で受けないのは、FileRow.svelte と同じ理由 -->
<div
  {id}
  class={['row', row.kind, { current }]}
  role="treeitem"
  aria-level={'open' in row ? 1 : 2}
  aria-expanded={'open' in row ? row.open : undefined}
  aria-selected={current}
  {@attach (el: HTMLElement) => on(el, 'click', (event) => onpress(event))}
>
  {#if row.kind === 'hit'}
    <span class="line">{row.hit.line}</span><span class="text" data-tooltip={row.hit.text}><Marked text={row.hit.text} marks={row.hit.marks} /></span>
  {:else}
    {#if 'open' in row}<span class={['arrow', { open: row.open }]}><Icon name="chevron-right" size={12} /></span>{/if}
    {#if row.kind === 'names'}
      <span class="text">{t('search-names')}</span>
    {:else}
      <FileIcon name={row.path} /><span class="text" data-tooltip={row.path}>{shownName(baseName(row.path))}</span><span class="folder">{shownName(folderOf(row.path))}</span>
    {/if}
    {#if 'count' in row}<span class="count">{row.count}</span>{/if}
  {/if}
</div>

<style>
  .row {
    display: flex;
    gap: var(--space-1);
    align-items: center;
    box-sizing: border-box;
    /* SearchPanel の HEIGHT と同じ */
    height: 24px;
    padding-inline: var(--space-2);
    font-size: var(--text-m);
  }

  .name,
  .hit {
    padding-inline-start: 26px;
  }

  .row:hover {
    background: color-mix(in srgb, var(--raised) 50%, transparent);
  }

  .current,
  .current:hover {
    background: var(--raised);
  }

  /* 一覧がキーボードの相手のとき */
  :global([role='tree']:focus) .current {
    outline: 1px solid var(--focus);
    outline-offset: -1px;
  }

  .arrow {
    display: grid;
    flex: none;
    place-items: center;
    width: 14px;
    color: var(--muted);
    transition: rotate 150ms;
  }

  .open {
    rotate: 90deg;
  }

  .text,
  .folder {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: pre;
  }

  .file .text,
  .name .text {
    flex: none;
    max-width: 70%;
  }

  .hit {
    font-family: var(--mono);
    font-size: var(--text-s);
  }

  .line,
  .folder,
  .count {
    color: var(--muted);
    font-size: var(--text-s);
  }

  .line {
    flex: none;
    min-width: 28px;
    text-align: end;
  }

  .count {
    margin-inline-start: auto;
  }
</style>
