<script lang="ts">
  import { getDocuments, getTranslate } from '../../app/context.ts';
  import Dialog from '../../components/Dialog.svelte';
  import { baseName } from '../../domain/document.ts';

  /** 保存していないファイルを閉じる前の確認。files は、そのパス。run は、保存したか、捨てると決めた後にすること。dropped は、閉じたら捨てるもの（続く確認で、やめることがある）。 */
  let { task, files, run, onClose }: { task: number; files: string[]; run: (dropped: string[]) => Promise<void>; onClose: () => void } = $props();
  const t = getTranslate();
  const documents = getDocuments();

  async function save() {
    if (!(await documents.saveAll(task, files))) return t('save-failed');
    await run([]);
    return null;
  }
  async function discard() {
    await run(files);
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
