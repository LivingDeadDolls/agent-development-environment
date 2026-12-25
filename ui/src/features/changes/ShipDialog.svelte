<script lang="ts">
  import { getTranslate } from '../../app/context.ts';
  import Dialog from '../../components/Dialog.svelte';
  import SelectField from '../../components/SelectField.svelte';
  import TextField from '../../components/TextField.svelte';

  /** 起点のブランチに直接プッシュする前に、新しいブランチに移すかを選んでもらう。ship に渡すのは、新しいブランチの名前（空なら自動。今のままなら null）。 */
  let { branch, ship, onClose }: { branch: string; ship: (name: string | null) => void; onClose: () => void } = $props();
  const t = getTranslate();
  let move = $state(true);
  let name = $state('');
  const options = $derived([
    { value: true, label: t('change-ship-move') },
    { value: false, label: t('change-ship-stay', { branch }) },
  ]);
  /** 時間がかかるので、閉じてから行う */
  async function run() {
    ship(move ? name.trim() : null);
    return null;
  }
</script>

<Dialog title={t('change-ship-title', { branch })} submit={t('change-ship')} cancel={t('dialog-cancel')} {run} {onClose}>
  <SelectField label={t('change-ship-to')} bind:value={move} {options} />
  {#if move}<TextField label={t('task-branch')} bind:value={name} placeholder={t('task-branch-example')} />{/if}
</Dialog>
