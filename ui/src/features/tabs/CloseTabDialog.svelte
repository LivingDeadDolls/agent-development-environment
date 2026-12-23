<script lang="ts">
  import { getTranslate } from '../../app/context.ts';
  import Dialog from '../../components/Dialog.svelte';

  /** 何かが動いている途中のものを閉じる前の確認。count は、終了するターミナルの数。title は、1 つのときの名前。others は、1 つを残してほかを閉じるとき。失敗は、タブの操作のほかの失敗と同じ所に出る。 */
  let { title, count, others = false, run, onClose }: { title: string; count: number; others?: boolean; run: () => Promise<void>; onClose: () => void } = $props();
  const t = getTranslate();
  const many = $derived(others ? t('pane-close-others-title') : t('group-close-title'));
</script>

<Dialog title={count > 1 ? many : t('tab-close-title', { tab: title })} submit={t('tab-close-submit')} cancel={t('dialog-cancel')} danger run={() => run().then(() => null)} {onClose}>
  {t('tab-close-detail', { count })}
</Dialog>
