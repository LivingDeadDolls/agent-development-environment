<script lang="ts">
  import { tick } from 'svelte';
  import { kindLabel } from '../../../app/change-label.ts';
  import { getTranslate } from '../../../app/context.ts';
  import type { DiffView, FileDiff } from '../../../app/diffs.svelte.ts';
  import Button from '../../../components/Button.svelte';
  import ChangeMark from '../../../components/ChangeMark.svelte';
  import FileCounts from '../../../components/FileCounts.svelte';
  import Icon from '../../../components/Icon.svelte';
  import { split as splitPath } from '../../../domain/changes.ts';
  import { shownName } from '../../../domain/files.ts';
  import { diffRows, type Gap } from '../../../domain/patch.ts';
  import type { Nearby } from './nearby.ts';
  import Rows from './Rows.svelte';

  /** 差分の中の、1 つのファイル。見える所の近くに来たら、中身を読む。 */
  interface Props {
    view: DiffView;
    diff: FileDiff;
    split: boolean;
    wrap: boolean;
    height: number;
    nearby: Nearby;
    /** 今いる行。ほかのファイルにいれば null */
    current: number | null;
    onmenu: (event: MouseEvent) => void;
  }
  let { view, diff, split, wrap, height, nearby, current, onmenu }: Props = $props();
  const t = getTranslate();
  /** 一度に描く行の数 */
  const PART = 60;
  const { file, patch } = $derived(diff);
  let el = $state<HTMLElement>();
  let near = $state(false);
  const shown = $derived(!diff.folded && !diff.large);
  $effect(() => (el ? nearby(el, (on) => (near = on)) : undefined));
  // 目当てのファイルへ移るときは、近くに来る前から読む
  $effect(() => {
    if (shown && diff.stale && (near || current !== null)) void view.want(diff);
  });

  /** 前か後が無いものは、隠れている行も無い */
  const whole = $derived(file.kind === 'added' || file.kind === 'deleted');
  const rows = $derived.by(() => (patch ? diffRows(patch, split, diff.opened, diff.text).filter(({ type }) => type !== 'gap' || !whole) : []));
  const parts = $derived(Array.from({ length: Math.ceil(rows.length / PART) }, (_, i) => ({ from: i * PART, rows: rows.slice(i * PART, (i + 1) * PART) })));
  /** 行の番号の桁の数 */
  const digits = $derived(Math.max(3, String(patch?.hunks.reduce((most, hunk) => Math.max(most, hunk.old + hunk.lines.length, hunk.new + hunk.lines.length), 0) ?? 0).length));
  const { name, folder } = $derived(splitPath(file.path));
  /** まだ読んでいないときの、おおよその高さ */
  const guess = $derived(Math.min((file.added ?? 0) + (file.deleted ?? 0) + 6, 400) * height);
  const inside = (from: number) => current !== null && current >= from && current < from + PART;

  /** 折りたたむ、折りたたんでいれば開く。途中まで送ってあるときに畳んだら、見出しに戻る（下のものが、数ファイル先まで上がってしまう） */
  async function fold() {
    diff.folded = !diff.folded;
    await tick();
    if (diff.folded) el?.scrollIntoView({ block: 'nearest' });
  }
  const open = (gap: Gap, from: number, to: number) => void view.open(diff, { from: Math.max(from, gap.new), to });

  /** 今の行の全部。 */
  export const now = () => rows;

  /** 見出しを、上に合わせる。 */
  export function show() {
    el?.scrollIntoView({ block: 'start' });
  }

  /** 行を、真ん中に見せる。 */
  export async function reveal(row: number) {
    await tick();
    el?.querySelector(`[data-row="${row}"]`)?.scrollIntoView({ block: 'center' });
  }
</script>

<section bind:this={el} data-path={file.path} aria-label={file.path}>
  <header data-hold role="presentation" oncontextmenu={onmenu}>
    <button type="button" aria-expanded={!diff.folded} aria-label={diff.folded ? t('diff-unfold', { file: name }) : t('diff-fold', { file: name })} onclick={fold}>
      <span class={['chevron', { open: !diff.folded }]}><Icon name="chevron-right" size={12} /></span>
      <ChangeMark area={file.area} kind={file.kind} label={kindLabel(t, file)} />
      <span class="path" data-tooltip={file.old ? `${file.old} → ${file.path}` : file.path}><bdi>{#if folder}<span class="folder">{shownName(folder)}/</span>{/if}{shownName(name)}</bdi></span>
    </button>
    <FileCounts added={file.added} deleted={file.deleted} />
  </header>
  {#if diff.folded}
    <!-- 見出しだけ -->
  {:else if diff.large}
    <div class="note"><span>{t('diff-large')}</span><Button label={t('diff-large-show')} size="small" onclick={() => (diff.forced = true)} /></div>
  {:else if patch}
    {#if patch.modes}<div class="note">{t('diff-modes', { before: patch.modes[0], after: patch.modes[1] })}</div>{/if}
    {#if patch.binary}
      <div class="note">{t('diff-binary')}</div>
    {:else if !patch.hunks.length && !patch.modes}
      <div class="note">{t('diff-same')}</div>
    {/if}
    <div class={['code', { wrapped: wrap || split }]} style:--row="{height}px" style:--digits={digits}>
      {#each parts as { from, rows } (from)}<Rows {rows} {from} {height} {nearby} current={inside(from) ? current : null} sealed={diff.sealed} onOpen={open} />{/each}
    </div>
    {#if patch.cut}<div class="note">{t('diff-cut')}</div>{/if}
  {:else if diff.failed}
    <div class="note">{t('diff-failed')}</div>
  {:else}
    <div data-hold style:height="{guess}px"></div>
  {/if}
</section>

<style>
  section {
    border-block-end: 1px solid var(--line);
  }

  header {
    position: sticky;
    top: 0;
    z-index: 1;
    display: flex;
    gap: var(--space-2);
    align-items: center;
    box-sizing: border-box;
    /* DiffPane の HEADER と同じ */
    height: 30px;
    padding-inline-end: var(--space-3);
    background: var(--raised);
    font-size: var(--text-m);
  }

  header > button {
    display: flex;
    flex: 1;
    gap: 6px;
    align-items: center;
    min-width: 0;
    height: 100%;
    padding-inline-start: var(--space-2);
    text-align: start;
  }

  .chevron {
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

  /* 長いパスは、終わりのファイルの名前が見えるように */
  .path {
    overflow: hidden;
    direction: rtl;
    text-align: start;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .folder {
    color: var(--muted);
  }

  .code {
    overflow-x: auto;
    overscroll-behavior-x: contain;
    user-select: text;
  }

  /* 横に長い行があっても、色が途中で切れないように */
  .code:not(.wrapped) > :global(div) {
    width: max-content;
    min-width: 100%;
  }

  .note {
    display: flex;
    gap: var(--space-2);
    align-items: center;
    padding: var(--space-2) var(--space-3);
    color: var(--muted);
    font-family: -apple-system, BlinkMacSystemFont, 'Hiragino Sans', sans-serif;
    font-size: var(--text-m);
  }
</style>
