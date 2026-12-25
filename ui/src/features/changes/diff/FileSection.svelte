<script lang="ts">
  import { tick, untrack } from 'svelte';
  import { kindLabel } from '../../../app/change-label.ts';
  import { getChanges, getTranslate } from '../../../app/context.ts';
  import type { DiffView, FileDiff } from '../../../app/diffs.svelte.ts';
  import type { TaskReview } from '../../../app/reviews.svelte.ts';
  import Button from '../../../components/Button.svelte';
  import ChangeMark from '../../../components/ChangeMark.svelte';
  import FileCounts from '../../../components/FileCounts.svelte';
  import Icon from '../../../components/Icon.svelte';
  import IconButton from '../../../components/IconButton.svelte';
  import type { Nearby } from '../../../components/nearby.ts';
  import { samePath, split as splitPath, type Conflict } from '../../../domain/changes.ts';
  import { shownName } from '../../../domain/files.ts';
  import { diffRows, isPicture, type Gap, type Patch } from '../../../domain/patch.ts';
  import { pickedIn, placeOf, withConflicts, withNotes, type Note, type ShownRow } from '../../../domain/review.ts';
  import ConflictBar from './ConflictBar.svelte';
  import ImageDiff from './ImageDiff.svelte';
  import NoteCard from './NoteCard.svelte';
  import NoteEditor from './NoteEditor.svelte';
  import Rows from './Rows.svelte';

  /** 差分の中の、1 つのファイル。見える所の近くに来たら、中身を読む。 */
  interface Props {
    view: DiffView;
    review: TaskReview;
    diff: FileDiff;
    split: boolean;
    wrap: boolean;
    height: number;
    nearby: Nearby;
    /** 探している文字（小文字） */
    word: string;
    /** 今いる行。ほかのファイルにいれば null */
    current: number | null;
    onmenu: (event: MouseEvent) => void;
    /** そのファイルを直しに行く。line は、見せる行 */
    onEdit: (line: number) => void;
  }
  let { view, review, diff, split, wrap, height, nearby, word, current, onmenu, onEdit }: Props = $props();
  const t = getTranslate();
  const changes = untrack(() => getChanges().of(view.task));
  /** 一度に描く行の数 */
  const PART = 60;
  /** メモの付いた、隠れている行の、前後も一緒に開く数 */
  const AROUND = 3;
  const { file, patch } = $derived(diff);
  let el = $state<HTMLElement>();
  let near = $state(false);
  const shown = $derived(!diff.folded && !diff.large);
  /** 書いている間は読み直さないので、変わっていれば、確認済みとは言えない */
  const viewed = $derived(!!patch && !(diff.stale && diff.held) && review.now.viewed.includes(patch.version));
  $effect(() => (el ? nearby(el, (on) => (near = on)) : undefined));
  // 目当てのファイルへ移るときは、近くに来る前から読む。確認済みのものは、たたんでいても、変わっていないかを見る
  $effect(() => {
    if (diff.stale && !diff.held && (near || current !== null) && (shown || viewed)) void view.want(diff);
  });
  // 確認したら、たたむ。その後に中身が変わったら、開く
  $effect.pre(() => {
    if (viewed === diff.viewed) return;
    diff.viewed = viewed;
    diff.folded = viewed && !diff.wanted;
    diff.wanted = false;
  });
  // 何も打っていない欄は、離れたら残さない（残っている間は、読み直されない）
  $effect(() => () => {
    if (!diff.words.trim()) diff.writing = null;
  });

  /** 前か後が無いものは、隠れている行も無い */
  const whole = $derived(file.kind === 'added' || file.kind === 'deleted');
  const lines = $derived.by(() => (patch ? diffRows(patch, split, diff.opened, diff.text).filter(({ type }) => type !== 'gap' || !whole) : []));
  /** 名前を変えたファイルには、前の名前で付けたものも出す。ほかの範囲では、行の無いもの（後から書いた所に付けたもの）は出さない */
  const notes = $derived(review.now.notes.filter(({ id, path }) => (samePath(path, file.path) || (file.kind === 'renamed' && samePath(path, file.old!))) && (view.live || diff.places[id])));
  const rows = $derived(withConflicts(withNotes(lines, notes, diff.places, diff.writing), diff.conflicts ?? []));
  const parts = $derived(Array.from({ length: Math.ceil(rows.length / PART) }, (_, i) => ({ from: i * PART, rows: rows.slice(i * PART, (i + 1) * PART) })));
  /** 行の番号の桁の数 */
  const digits = $derived(Math.max(3, String(patch?.hunks.reduce((most, hunk) => Math.max(most, hunk.old + hunk.lines.length, hunk.new + hunk.lines.length), 0) ?? 0).length));
  const { name, folder } = $derived(splitPath(file.path));
  /** まだ読んでいないときの、おおよその高さ */
  const guess = $derived(Math.min((file.added ?? 0) + (file.deleted ?? 0) + 6, 400) * height);
  /** コードの色分け。どの差分のものかも覚え、差分が替わったら使わない */
  let colored = $state.raw<{ of: Patch; colors: Awaited<ReturnType<typeof import('../../../app/highlight.ts').colorsOf>> } | null>(null);
  $effect(() => {
    const { text } = diff;
    const of = patch;
    if (!near || !shown || !of?.hunks.length || of.binary) return;
    let current = true;
    // CodeMirror は大きいので、使うときに読み込む。色が付かないだけなので、できなくても知らせない
    void import('../../../app/highlight.ts')
      .then(({ colorsOf }) => colorsOf(file.path, of.hunks, text))
      .then((colors) => current && (colored = { of, colors }), () => {});
    return () => (current = false);
  });
  const inside = (from: number) => current !== null && current >= from && current < from + PART;

  /** 折りたたむ、折りたたんでいれば開く。途中まで送ってあるときに畳んだら、見出しに戻る（下のものが、数ファイル先まで上がってしまう） */
  async function fold() {
    diff.folded = !diff.folded;
    await tick();
    if (diff.folded) el?.scrollIntoView({ block: 'nearest' });
  }
  const open = (gap: Gap, from: number, to: number) => void view.open(diff, { from: Math.max(from, gap.new), to });

  /** 行の中に出ていないメモ */
  const absent = $derived.by(() => {
    const put = new Set(rows.flatMap((row) => (row.type === 'note' ? [row.note.id] : [])));
    return notes.filter(({ id }) => !put.has(id) && id !== diff.writing?.note);
  });
  /** そのうち、行が隠れているだけのもの */
  const hidden = $derived(absent.filter(({ id, old }) => !!diff.places[id] && !old && !!patch?.hunks.length && !patch.cut && !whole && !diff.opened.some(({ from, to }) => from <= diff.places[id]![0] && diff.places[id]![1] <= to)));
  $effect(() => {
    const [first] = hidden;
    if (first && shown) void view.open(diff, { from: Math.max(diff.places[first.id]![0] - AROUND, 1), to: diff.places[first.id]![1] + AROUND });
  });

  /** メモを付けるために、選んでいる行 */
  let picking = $state.raw<{ from: number; to: number; old: boolean } | null>(null);
  const picked = $derived<[number, number] | null>(picking && [Math.min(picking.from, picking.to), Math.max(picking.from, picking.to)]);
  /** 押した行の、どちらの側に付けるか。消した行は、前の側 */
  function sideOf(row: ShownRow | undefined, left: boolean): boolean {
    if (row?.type === 'line') return row.line.kind === 'remove';
    return row?.type === 'pair' && left && row.pair.left?.kind === 'remove';
  }
  /** 行の番号を押して、そのまま下か上へ動かすと、続きの行も選ぶ */
  function pick(event: PointerEvent, row: number, left: boolean) {
    if (event.button !== 0) return;
    event.preventDefault();
    picking = { from: row, to: row, old: sideOf(rows[row], left) };
    // 離すまでに読み直すと、別の行に付いてしまう
    diff.picking = true;
    const stop = new AbortController();
    const { signal } = stop;
    const move = ({ clientX, clientY }: PointerEvent) => {
      const at = document.elementFromPoint(clientX, clientY)?.closest<HTMLElement>('[data-row]');
      if (picking && at && el?.contains(at)) picking = { ...picking, to: Number(at.dataset.row) };
    };
    const end = (take: boolean) => {
      stop.abort();
      if (take && picking) write(pickedIn(rows, picking.from, picking.to, picking.old));
      picking = null;
      diff.picking = false;
    };
    window.addEventListener('pointermove', move, { signal });
    window.addEventListener('pointerup', () => end(true), { signal });
    window.addEventListener('pointercancel', () => end(false), { signal });
  }

  /** この画面で、書く欄を開いた。前から残っていたものなら、キーボードを受け取らない（使っている所から奪ってしまう） */
  let fresh = $state(false);
  /** メモを書く欄を出す。打ったものがあれば、消さない（新しいメモなら、付ける行だけを替える）。 */
  function write(at: ReturnType<typeof pickedIn>, note: Note | null = null) {
    if (!at) return;
    const { writing, words } = diff;
    if (writing && words.trim() && (note || writing.note !== null)) return el?.querySelector('textarea')?.focus();
    if (note) diff.words = note.text;
    fresh = true;
    const { old, from, to, quote, before, after } = at;
    diff.writing = { old, from, to, quote, before, after, note: note?.id ?? null };
  }
  function edit(note: Note) {
    const [from, to] = placeOf(note, diff.places) ?? [note.from, note.to];
    write({ ...note, from, to }, note);
  }
  function close() {
    diff.writing = null;
    diff.words = '';
    el?.closest<HTMLElement>('[role="region"]')?.focus({ preventScroll: true });
  }
  let saving = false;
  async function save() {
    const { writing, words } = diff;
    if (!writing || saving) return;
    saving = true;
    const { note, ...at } = writing;
    const text = words.trim();
    // 直している間に消されていたら、新しく付ける
    const fresh = !review.now.notes.some(({ id }) => id === note);
    const done = await review.act(fresh ? { do: 'note', path: at.old ? (file.old ?? file.path) : file.path, ...at, text } : { do: 'edit', note: note!, text });
    saving = false;
    if (done) close();
  }

  /** ぶつかった 1 か所を決める。 */
  const settle = ({ line, mark }: Conflict, take: 'ours' | 'theirs' | 'both') => void changes.act({ do: 'settle', path: file.path, line, mark, take });

  async function mark(on: boolean) {
    if (on && !diff.words.trim()) diff.writing = null;
    if (!patch) await view.want(diff);
    diff.wanted = false;
    if (diff.patch) await review.act({ do: 'view', version: diff.patch.version, on });
  }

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

  /** 行に、メモを付ける。 */
  export function comment(row: number) {
    write(pickedIn(rows, row, row, sideOf(rows[row], true)));
  }

  /** メモを、真ん中に見せる。隠れている行のものなら、開いてから */
  export async function showNote(note: Note) {
    el?.scrollIntoView({ block: 'start' });
    // 遠くのかたまりは、まだ描いていない。先に、おおよその所まで動かす
    const at = rows.findIndex((row) => row.type === 'note' && row.note.id === note.id);
    if (at >= 0) el?.querySelectorAll('[data-part]')[Math.floor(at / PART)]?.scrollIntoView({ block: 'center' });
    for (let i = 0; i < 10; i++) {
      const card = el?.querySelector(`[data-note="${note.id}"]`);
      if (card) return card.scrollIntoView({ block: 'center' });
      await new Promise(requestAnimationFrame);
    }
  }
</script>

{#snippet between(row: ShownRow)}
  {#if row.type === 'conflict'}
    <ConflictBar conflict={row.conflict} rebasing={changes.now?.doing?.operation === 'rebase'} disabled={!!changes.busy} onTake={(take) => settle(row.conflict, take)} />
  {:else if row.type === 'note'}
    <NoteCard note={row.note} place={placeOf(row.note, diff.places)} onEdit={() => edit(row.note)} onRemove={() => void review.act({ do: 'remove', notes: [row.note.id] })} />
  {:else if row.type === 'write' && diff.writing}
    <NoteEditor writing={diff.writing} bind:text={diff.words} focus={fresh} onSave={save} onCancel={close} onLeave={() => (diff.writing = null)} />
  {/if}
{/snippet}

<section bind:this={el} data-path={file.path} aria-label={file.path}>
  <header data-hold role="presentation" oncontextmenu={onmenu}>
    <button type="button" aria-expanded={!diff.folded} aria-label={diff.folded ? t('diff-unfold', { file: name }) : t('diff-fold', { file: name })} onclick={fold}>
      <span class={['chevron', { open: !diff.folded }]}><Icon name="chevron-right" size={12} /></span>
      <ChangeMark area={file.area} kind={file.kind} label={kindLabel(t, file)} />
      <span class="path" data-tooltip={file.old ? `${file.old} → ${file.path}` : file.path}>{#if folder}<span class="folder">{shownName(folder)}/</span>{/if}<span>{shownName(name)}</span></span>
    </button>
    {#if file.area === 'conflicted' && diff.conflicts}
      <span class="conflicts">
        {#if diff.conflicts.length}<span class="left">{t('conflict-left', { count: diff.conflicts.length })}</span>
        {:else}<Button label={t('change-resolve')} size="small" disabled={!!changes.busy} onclick={() => void changes.act({ do: 'resolve', path: file.path, take: 'now' })} />{/if}
      </span>
    {/if}
    {#if notes.length}<span class="notes"><Icon name="chat" size={12} />{notes.length}</span>{/if}
    <FileCounts added={file.added} deleted={file.deleted} />
    {#if view.live && file.kind !== 'deleted' && !file.submodule && !patch?.binary}<IconButton icon="compose" label={t('diff-edit', { file: name })} onclick={() => onEdit(patch?.hunks[0]?.new ?? 0)} />{/if}
    <span class={['viewed', { on: viewed }]}><IconButton icon="check" label={viewed ? t('diff-viewed') : t('diff-view')} aria-pressed={viewed} onclick={() => void mark(!viewed)} /></span>
  </header>
  {#if diff.folded}
    <!-- 見出しだけ -->
  {:else if diff.large}
    <div class="note"><span>{t('diff-large')}</span><Button label={t('diff-large-show')} size="small" onclick={() => (diff.forced = true)} /></div>
  {:else if patch}
    {#if patch.modes}<div class="note">{t('diff-modes', { before: patch.modes[0], after: patch.modes[1] })}</div>{/if}
    {#if patch.binary && isPicture(file.path)}
      {#if near}<ImageDiff {view} {diff} />{/if}
    {:else if patch.binary}
      <div class="note">{t('diff-binary')}</div>
    {:else if !patch.hunks.length && !patch.modes}
      <div class="note">{t('diff-same')}</div>
    {/if}
    <!-- 付けた行が書き換えられたもの -->
    {#each absent.filter((note) => !hidden.includes(note)) as note (note.id)}
      <NoteCard {note} place={placeOf(note, diff.places)} alone onEdit={() => edit(note)} onRemove={() => void review.act({ do: 'remove', notes: [note.id] })} />
    {/each}
    <div class={['code', { wrapped: wrap || split }]} style:--row="{height}px" style:--digits={digits}>
      {#each parts as { from, rows } (from)}<Rows {rows} {from} {height} {nearby} current={inside(from) ? current : null} {word} colors={colored && colored.of === patch ? colored.colors : null} {picked} sealed={diff.sealed} onPick={pick} onOpen={open} {between} />{/each}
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
    container-type: inline-size;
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
    padding-inline-end: var(--space-1);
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

  .conflicts {
    flex: none;
    font-family: -apple-system, BlinkMacSystemFont, 'Hiragino Sans', sans-serif;
    font-size: var(--text-s);
  }

  .left {
    color: var(--warn);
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

  .path {
    display: flex;
    align-items: baseline;
    min-width: 0;
    white-space: pre;
  }

  .path > span {
    overflow: hidden;
    flex: none;
    max-width: 100%;
    text-overflow: ellipsis;
  }

  /* 長いパスは、終わりのほうが見えるように（書き方の理由は、../ChangeRow.svelte）。縮めるのは、フォルダだけ */
  .path > .folder {
    flex: 0 1 auto;
    color: var(--muted);
    direction: rtl;
  }

  .folder::before,
  .folder::after {
    content: '\200e';
  }

  .notes {
    display: flex;
    gap: 2px;
    align-items: center;
    color: var(--muted);
    font-size: var(--text-s);
  }

  .on :global(button) {
    background: color-mix(in srgb, var(--accent) 25%, transparent);
    color: var(--accent);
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
