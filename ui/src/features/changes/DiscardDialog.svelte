<script lang="ts">
  import type { TaskChanges } from '../../app/changes.svelte.ts';
  import { getTranslate } from '../../app/context.ts';
  import Dialog from '../../components/Dialog.svelte';
  import { split, type ChangedFile } from '../../domain/changes.ts';

  /** 変更を破棄する前の確認。まだ管理していないファイルは、無くなると書く。 */
  let { changes, files, onClose }: { changes: TaskChanges; files: ChangedFile[]; onClose: () => void } = $props();
  const t = getTranslate();
  /** 並べる名前の数 */
  const LISTED = 8;
  const fresh = $derived(files.filter(({ area }) => area === 'untracked').length);
  const count = $derived(files.length);
</script>

<Dialog
  title={t('change-discard-title', { count, file: files[0] ? split(files[0].path).name : '' })}
  submit={t('change-discard-submit')}
  cancel={t('dialog-cancel')}
  danger
  run={async () => {
    // 確かめている間に増えたものは、入れない
    void changes.discard(files.map(({ path }) => path));
    return null;
  }}
  {onClose}
>
  <div>
    {#if count > 1}
      <ul>
        {#each files.slice(0, LISTED) as { area, path } (`${area} ${path}`)}<li>{path}</li>{/each}
        {#if count > LISTED}<li>{t('file-tree-more', { count: count - LISTED })}</li>{/if}
      </ul>
    {/if}
    {#if fresh}<p>{t('change-discard-fresh', { count: fresh })}</p>{/if}
    <p>{t('change-discard-detail')}</p>
  </div>
</Dialog>

<style>
  div {
    display: grid;
    gap: var(--space-2);
    color: var(--muted);
    font-size: var(--text-m);
  }

  ul,
  p {
    margin: 0;
  }

  ul {
    padding: 0;
    list-style: none;
  }

  li {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
</style>
