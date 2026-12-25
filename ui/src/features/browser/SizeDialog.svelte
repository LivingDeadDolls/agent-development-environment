<script lang="ts">
  import { untrack } from 'svelte';
  import { getAttempt, getTranslate } from '../../app/context.ts';
  import Dialog from '../../components/Dialog.svelte';
  import SwitchField from '../../components/SwitchField.svelte';
  import TextField from '../../components/TextField.svelte';
  import type { Look } from '../../domain/page.ts';

  /** ページの画面の大きさを、数字で決める。 */
  let { look, onSize, onClose }: { look: Look; onSize: (width: number, height: number, mobile: boolean) => Promise<void>; onClose: () => void } = $props();
  const t = getTranslate();
  const attempt = getAttempt();
  let [width, height] = $state(untrack(() => look.size ?? [1280, 800]).map(String) as [string, string]);
  let mobile = $state(untrack(() => look.mobile));
</script>

<Dialog title={t('page-size-title')} submit={t('page-size-submit')} cancel={t('dialog-cancel')} disabled={!Number(width) || !Number(height)} run={() => attempt(() => onSize(Math.round(Number(width)), Math.round(Number(height)), mobile))} {onClose}>
  <div>
    <TextField label={t('page-size-width')} inputmode="numeric" bind:value={width} />
    <TextField label={t('page-size-height')} inputmode="numeric" bind:value={height} />
  </div>
  <SwitchField label={t('page-size-mobile')} bind:checked={mobile} />
</Dialog>

<style>
  div {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: var(--space-3);
  }
</style>
