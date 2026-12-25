<script lang="ts">
  import { getFormat, getTranslate } from '../../app/context.ts';
  import type { OpenFile } from '../../app/documents.svelte.ts';
  import Button from '../../components/Button.svelte';
  import IconButton from '../../components/IconButton.svelte';

  /** 直している間に外で変わったことと、保存できなかった理由。どうするかを、ここで選ぶ。 */
  let { file }: { file: OpenFile } = $props();
  const t = getTranslate();
  const format = getFormat();
  const error = $derived(file.error ?? file.untidy);
</script>

{#if file.conflict === 'changed'}
  <div role="alert">
    <span>{t('file-conflict-changed')}</span>
    <Button label={t('file-compare')} size="small" onclick={() => file.compare()} />
    <Button label={t('file-reload')} size="small" onclick={() => void file.reload()} />
    <Button label={t('file-overwrite')} size="small" onclick={() => void file.overwrite()} />
    <IconButton icon="close" size={12} label={t('file-later')} onclick={() => (file.conflict = null)} />
  </div>
{:else if file.conflict === 'gone'}
  <div role="alert">
    <span>{t('file-conflict-gone')}</span>
    <Button label={t('file-recreate')} size="small" onclick={() => void file.overwrite()} />
  </div>
{:else if file.against !== null}
  <div>
    <span>{t('file-comparing')}</span>
    <Button label={t('file-save')} size="small" onclick={() => void file.save()} />
    <IconButton icon="close" size={12} label={t('file-compare-close')} onclick={() => file.uncompare()} />
  </div>
{/if}
{#if error}
  <div class="error" role="alert">
    <span>{format(error.key, error.args)}</span>
    <IconButton icon="close" size={12} label={t('error-close')} onclick={() => (file.error = file.untidy = null)} />
  </div>
{/if}

<style>
  div {
    display: flex;
    flex: none;
    flex-wrap: wrap;
    gap: var(--space-2);
    align-items: center;
    padding: var(--space-1) var(--space-2) var(--space-1) var(--space-3);
    border-block-end: 1px solid var(--line);
    background: var(--raised);
    font-size: var(--text-m);
  }

  span {
    flex: 1;
    min-width: 120px;
    overflow-wrap: anywhere;
    user-select: text;
  }

  .error {
    color: var(--err);
  }
</style>
