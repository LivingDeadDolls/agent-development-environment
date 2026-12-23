<script lang="ts">
  import { getTranslate } from '../../app/context.ts';
  import Dialog from '../../components/Dialog.svelte';

  /** 何かが動いている途中のものを閉じる前の確認。count は、終了するターミナルの数。title は、1 つのときの名前。失敗は、タブの操作のほかの失敗と同じ所に出る。 */
  let { title, count, run, onClose }: { title: string; count: number; run: () => Promise<void>; onClose: () => void } = $props();
  const t = getTranslate();
</script>

<Dialog title={count > 1 ? t('group-close-title') : t('tab-close-title', { tab: title })} submit={t('tab-close-submit')} cancel={t('dialog-cancel')} danger run={() => run().then(() => null)} {onClose}>
  {t('tab-close-detail', { count })}
</Dialog>
