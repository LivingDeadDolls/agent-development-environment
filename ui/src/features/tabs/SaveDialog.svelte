<script lang="ts">
  import { getDocuments, getTranslate } from '../../app/context.ts';
  import Dialog from '../../components/Dialog.svelte';
  import { baseName } from '../../domain/document.ts';

  /** 保存していないファイルを閉じる前の確認。files は、そのパス。run は、保存したか、捨てた後にすること。 */
  let { task, files, run, onClose }: { task: number; files: string[]; run: () => Promise<void>; onClose: () => void } = $props();
  const t = getTranslate();
  const documents = getDocuments();

  async function save() {
    if (!(await documents.saveAll(task, files))) return t('save-failed');
    await run();
    return null;
  }
  async function discard() {
    await documents.discardAll(task, files);
    await run();
    return null;
  }
</script>

<Dialog
  title={files.length === 1 ? t('save-title', { file: baseName(files[0]) }) : t('save-title-many', { count: files.length })}
  submit={t('file-save')}
  cancel={t('dialog-cancel')}
  run={save}
  other={{ label: t('save-discard'), run: discard }}
  {onClose}
>
  {t('save-detail')}
</Dialog>
