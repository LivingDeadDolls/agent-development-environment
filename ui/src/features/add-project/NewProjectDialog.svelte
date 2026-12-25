<script lang="ts">
  import { getAttempt, getProjects, getTranslate } from '../../app/context.ts';
  import Dialog from '../../components/Dialog.svelte';
  import SwitchField from '../../components/SwitchField.svelte';
  import TextField from '../../components/TextField.svelte';
  import PlaceField from './PlaceField.svelte';

  /** 空のフォルダを作って、プロジェクトにする。 */
  let { onClose }: { onClose: () => void } = $props();
  const t = getTranslate();
  const attempt = getAttempt();
  const projects = getProjects();
  let name = $state('');
  let place = $state('');
  let repository = $state(true);
</script>

<Dialog title={t('project-new')} submit={t('task-create')} working={t('task-creating')} cancel={t('dialog-cancel')} disabled={!name.trim()} run={() => attempt(() => projects.create(place, name, repository))} {onClose}>
  <TextField label={t('project-folder-name')} bind:value={name} autofocus placeholder={t('project-folder-name-example')} />
  <PlaceField bind:value={place} />
  <SwitchField label={t('project-repository')} bind:checked={repository} />
</Dialog>
