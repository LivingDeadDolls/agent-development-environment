<script lang="ts">
  import type { Snippet } from 'svelte';
  import { ago } from '../../app/ago.ts';
  import { getChanges, getFiles, getTranslate } from '../../app/context.ts';
  import type { OpenFile } from '../../app/documents.svelte.ts';
  import { lineBefore, type Blame } from '../../domain/document.ts';
  import type { Cursor } from './editor.ts';

  /** ファイルの下の細い帯。children は、右の端に足すもの。場所と、今いる所と、いつもと違うこと（直せない理由・文字コード・改行）。 */
  let { file, cursor, children }: { file: OpenFile; cursor: Cursor | null; children?: Snippet } = $props();
  const t = getTranslate();
  const locks = $derived({ binary: null, large: null, outside: t('file-locked-outside'), packed: t('file-locked-packed'), denied: t('file-locked-denied'), encoding: t('file-locked-encoding') });
  const lock = $derived(file.document?.locked && locks[file.document.locked]);
  const format = $derived(file.document?.format);
  const marking = $derived(file.committed !== null);
  const same = $derived(marking && !file.dirty && file.document?.text === file.committed);

  const { port } = getFiles();
  const changes = getChanges();
  /** カーソルが止まってから、聞くまで（ミリ秒） */
  const PAUSE = 300;
  /** カーソルの行を、最後に変えたコミット */
  let blame = $state.raw<Blame | null>(null);
  const about = $derived(blame && t('blame-line', { author: blame.author, when: ago(blame.time), summary: blame.summary }));
  $effect(() => {
    void [file.changes, file.document?.version];
    const at = cursor?.line;
    let gone = false;
    const timer = setTimeout(async () => {
      const line = at && (file.dirty ? lineBefore(file.document?.text ?? '', file.text, at) : at);
      const found = line ? await port.blame(file.task, file.path, line).catch(() => null) : null;
      if (!gone) blame = found;
    }, PAUSE);
    return () => {
      gone = true;
      clearTimeout(timer);
    };
  });
</script>

<footer>
  <span class="path" data-tooltip={file.path}>{file.path}</span>
  {#if blame}<button type="button" data-tooltip={about} onclick={() => changes.of(file.task).show({ kind: 'commit', id: blame!.commit }, null)}>{about}</button>{/if}
  {#if lock}<span class="lock">{lock}</span>{/if}
  {#if format && (format.encoding !== 'UTF-8' || format.bom)}<span>{format.bom ? t('file-bom', { encoding: format.encoding }) : format.encoding}</span>{/if}
  {#if format?.crlf}<span>{t('file-crlf')}</span>{/if}
  {#if file.document?.text !== null}
    {#if same}<span>{t('change-none')}</span>{/if}
    <button type="button" class={{ marking }} aria-pressed={marking} disabled={file.against !== null} onclick={() => void file.mark(!marking)}>{t('file-changes')}</button>
  {/if}
  {#if cursor}<span>{cursor.selected ? t('file-selected', { count: cursor.selected }) : t('file-cursor', { line: cursor.line, column: cursor.column })}</span>{/if}
  {@render children?.()}
</footer>

<style>
  footer {
    display: flex;
    flex: none;
    gap: var(--space-3);
    align-items: center;
    height: 22px;
    padding-inline: var(--space-3) var(--space-2);
    border-block-start: 1px solid var(--line);
    color: var(--muted);
    font-size: var(--text-s);
    font-variant-numeric: tabular-nums;
    white-space: nowrap;
  }

  /* 狭いときは、パスより先に縮める */
  button {
    overflow: hidden;
    flex: 0 1000 auto;
    min-width: 0;
    text-overflow: ellipsis;
  }

  button:hover {
    color: var(--fg);
  }

  .path {
    overflow: hidden;
    flex: 1 1 auto;
    text-overflow: ellipsis;
  }

  button {
    padding-inline: 6px;
    border-radius: var(--radius-s);
    font-size: var(--text-s);
  }

  button:hover:enabled,
  .marking {
    background: var(--raised);
    color: var(--fg);
  }

  .lock {
    color: var(--warn);
  }
</style>
