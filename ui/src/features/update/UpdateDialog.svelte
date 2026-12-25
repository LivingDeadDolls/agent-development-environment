<script lang="ts">
  import { onMount } from 'svelte';
  import { getAttempt, getTranslate, getUpdates } from '../../app/context.ts';
  import Dialog from '../../components/Dialog.svelte';

  /** 新しい版に入れ替えてよいかの確認と、ダウンロードの進み。済むと、アプリが開き直される。 */
  let { version, onClose }: { version: string; onClose: () => void } = $props();
  const t = getTranslate();
  const attempt = getAttempt();
  const updates = getUpdates();
  // アプリを開いたままの間に、もっと新しい版が出ているか、取り下げられていることがある
  onMount(() => void updates.check());
  /** ダウンロードの済んだ割合（%）。始める前は null */
  let percent = $state<number | null>(null);

  async function run() {
    percent = 0;
    const failed = await attempt(() => updates.port.install((now) => (percent = now)));
    percent = null;
    return failed;
  }
</script>

<Dialog
  title={t('update-title', { version })}
  submit={percent !== null ? t('update-downloading', { percent }) : updates.checking ? t('update-checking') : t('update-submit')}
  cancel={t('dialog-cancel')}
  disabled={updates.checking}
  {run}
  stop={updates.port.cancel}
  {onClose}
>
  {t('update-detail')}
</Dialog>
