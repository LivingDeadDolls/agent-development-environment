<script lang="ts">
  import { getTranslate } from '../../../app/context.ts';
  import IconButton from '../../../components/IconButton.svelte';
  import { rangeOf, type Note } from '../../../domain/review.ts';

  /** 行に付けたメモ 1 つ。place は、今の行。書き換えられて見つからなければ null。alone は、行から離して出すもので、付けた行の中身も見せる。 */
  let { note, place, alone = false, onEdit, onRemove }: { note: Note; place: [number, number] | null; alone?: boolean; onEdit: () => void; onRemove: () => void } = $props();
  const t = getTranslate();
  const range = $derived(rangeOf(...(place ?? [note.from, note.to])));
</script>

<div class={['card', { sent: note.sent }]} data-hold data-note={note.id} role="note" aria-label={t('note-on', { range })}>
  <div class="head">
    <span>{place ? t('note-on', { range }) : t('note-lost', { range })}{#if note.sent}<span class="mark">{t('note-sent')}</span>{/if}</span>
    <IconButton icon="compose" size={13} label={t('note-edit')} onclick={onEdit} />
    <IconButton icon="close" size={13} label={t('note-remove')} onclick={onRemove} />
  </div>
  {#if alone && note.quote}<pre>{note.quote}</pre>{/if}
  <p>{note.text}</p>
</div>

<style>
  .card {
    position: sticky;
    left: 0;
    box-sizing: border-box;
    width: min(100cqi, 720px);
    padding: var(--space-1) var(--space-2) var(--space-2) var(--space-3);
    border-block: 1px solid var(--line);
    border-inline-start: 2px solid var(--accent);
    background: var(--panel);
    font-family: -apple-system, BlinkMacSystemFont, 'Hiragino Sans', sans-serif;
    font-size: var(--text-m);
    line-height: 1.6;
  }

  .sent {
    border-inline-start-color: var(--line);
  }

  .head {
    display: flex;
    align-items: center;
    color: var(--muted);
    font-size: var(--text-s);
    user-select: none;
  }

  .head > span {
    flex: 1;
  }

  .mark {
    margin-inline-start: var(--space-2);
  }

  p {
    margin: 0;
    overflow-wrap: anywhere;
    white-space: pre-wrap;
  }

  pre {
    overflow: auto;
    max-height: 9lh;
    margin: 0 0 var(--space-1);
    padding: var(--space-1) var(--space-2);
    border-radius: var(--radius-s);
    background: var(--raised);
    color: var(--muted);
    font-family: Menlo, 'Terminal CJK', monospace;
    font-size: var(--text-s);
    tab-size: 4;
  }
</style>
