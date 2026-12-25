<script lang="ts">
  import { untrack } from 'svelte';
  import { getAttempt, getProjects, getTranslate } from '../../app/context.ts';
  import Button from '../../components/Button.svelte';
  import Dialog from '../../components/Dialog.svelte';
  import PickList from '../../components/PickList.svelte';
  import SwitchField from '../../components/SwitchField.svelte';

  /** 中にリポジトリのあるフォルダを、どう足すか。1 つのプロジェクトにするか、中のものを別々に足す。 */
  let { folder, inside, onClose }: { folder: string; inside: string[]; onClose: () => void } = $props();
  const t = getTranslate();
  const attempt = getAttempt();
  const projects = getProjects();
  let separate = $state(true);
  let chosen = $state.raw(untrack(() => inside));
  const picks = $derived(inside.map((one) => ({ value: one, name: one.slice(folder.length + 1), detail: '' })));
</script>

<Dialog title={t('project-add')} submit={t('project-add-submit')} cancel={t('dialog-cancel')} disabled={separate && !chosen.length} run={() => attempt(() => projects.add(separate ? chosen : [folder]))} {onClose}>
  <SwitchField label={t('project-inside-separate', { count: inside.length })} bind:checked={separate} />
  {#if separate}
    <div class="list"><PickList label={t('project-add')} {picks} many bind:chosen /></div>
    {#if inside.length > 1}
      <div><Button size="small" label={chosen.length ? t('project-inside-none') : t('project-inside-all')} onclick={() => (chosen = chosen.length ? [] : inside)} /></div>
    {/if}
  {:else}
    <p>{t('project-inside-one', { folder: folder.split('/').at(-1)! })}</p>
  {/if}
</Dialog>

<style>
  .list {
    overflow-y: auto;
    max-height: 40vh;
  }

  p {
    margin: 0;
    color: var(--muted);
    font-size: var(--text-m);
    overflow-wrap: anywhere;
  }
</style>
