<script lang="ts">
  import { getAttempt, getProjects, getTranslate } from '../../app/context.ts';
  import Dialog from '../../components/Dialog.svelte';
  import TextField from '../../components/TextField.svelte';
  import PlaceField from './PlaceField.svelte';

  /** URL を決めて、クローンを始める。始まったら閉じ、進み具合はサイドバーに出す。 */
  let { onClose }: { onClose: () => void } = $props();
  const t = getTranslate();
  const attempt = getAttempt();
  const projects = getProjects();
  let url = $state('');
  let place = $state('');
  let name = $state('');
  /** 名前を書かないときの、フォルダの名前。決めるのは core（crates/adapter-git-worktree/src/source.rs の name_of） */
  const usual = $derived(url.trim().replace(/\/+$/, '').split(/[/:]/).at(-1)!.replace(/\.git$/, ''));
</script>

<Dialog title={t('project-clone')} submit={t('project-clone-submit')} cancel={t('dialog-cancel')} disabled={!url.trim()} run={() => attempt(() => projects.clone(url, place, name))} {onClose}>
  <TextField label={t('project-url')} bind:value={url} autofocus placeholder={t('project-url-example')} />
  <PlaceField bind:value={place} />
  <TextField label={t('project-folder-name')} bind:value={name} placeholder={usual || t('project-folder-name-usual')} />
</Dialog>
