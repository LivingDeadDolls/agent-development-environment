<script lang="ts">
  import type { TaskChanges } from '../../app/changes.svelte.ts';
  import { getTranslate } from '../../app/context.ts';
  import Dialog from '../../components/Dialog.svelte';
  import SelectField from '../../components/SelectField.svelte';
  import type { Changes } from '../../domain/changes.ts';

  /** 起点のブランチの新しい分を取り込む前に、やり方を選んでもらう。 */
  let { changes, now, onClose }: { changes: TaskChanges; now: Changes; onClose: () => void } = $props();
  const t = getTranslate();
  let merge = $state(false);
  const base = $derived(now.base?.name ?? '');
  const own = $derived(now.base?.ahead ?? 0);
  /** 変更が残っていると、途中で止まったときに戻せない */
  const dirty = $derived(now.files.some(({ area }) => area !== 'untracked'));
  /** 時間がかかるので、閉じてから行う。途中でやめるボタンと、できなかった理由は、コミットの欄に出る */
  async function run() {
    void changes.act({ do: 'update', merge });
    return null;
  }
  const options = $derived([
    { value: false, label: t('change-update-rebase') },
    { value: true, label: t('change-update-merge') },
  ]);
</script>

<Dialog title={t('change-update-title', { branch: base })} submit={t('change-update-submit')} cancel={t('dialog-cancel')} disabled={dirty} {run} {onClose}>
  <SelectField label={t('change-update-how')} bind:value={merge} {options} />
  <p>{dirty ? t('error-change-dirty') : merge ? t('change-update-merge-detail') : t('change-update-rebase-detail', { count: own })}</p>
  {#if !merge && !dirty && now.upstream}<p>{t('change-update-pushed')}</p>{/if}
</Dialog>

<style>
  p {
    margin: 0;
    color: var(--muted);
    font-size: var(--text-m);
  }
</style>
