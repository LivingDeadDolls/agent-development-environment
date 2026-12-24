<script lang="ts">
  import { getTranslate } from '../../app/context.ts';
  import type { OpenFile } from '../../app/documents.svelte.ts';
  import type { Cursor } from './editor.ts';

  /** ファイルの下の細い帯。場所と、今いる所と、いつもと違うこと（直せない理由・文字コード・改行）。 */
  let { file, cursor }: { file: OpenFile; cursor: Cursor | null } = $props();
  const t = getTranslate();
  const locks = $derived({ binary: null, large: null, outside: t('file-locked-outside'), denied: t('file-locked-denied'), encoding: t('file-locked-encoding') });
  const lock = $derived(file.document?.locked && locks[file.document.locked]);
  const format = $derived(file.document?.format);
  const marking = $derived(file.committed !== null);
  const same = $derived(marking && !file.dirty && file.document?.text === file.committed);
</script>

<footer>
  <span class="path" data-tooltip={file.path}>{file.path}</span>
  {#if lock}<span class="lock">{lock}</span>{/if}
  {#if format && (format.encoding !== 'UTF-8' || format.bom)}<span>{format.bom ? t('file-bom', { encoding: format.encoding }) : format.encoding}</span>{/if}
  {#if format?.crlf}<span>{t('file-crlf')}</span>{/if}
  {#if file.document?.text !== null}
    {#if same}<span>{t('change-none')}</span>{/if}
    <button type="button" class={{ marking }} aria-pressed={marking} disabled={file.against !== null} onclick={() => void file.mark(!marking)}>{t('file-changes')}</button>
  {/if}
  {#if cursor}<span>{cursor.selected ? t('file-selected', { count: cursor.selected }) : t('file-cursor', { line: cursor.line, column: cursor.column })}</span>{/if}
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

  .path {
    overflow: hidden;
    flex: 1;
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
