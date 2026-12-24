<script lang="ts">
  import { untrack } from 'svelte';
  import { getAttempt, getTranslate, getWorkspace } from '../../app/context.ts';
  import Dialog from '../../components/Dialog.svelte';
  import TextField from '../../components/TextField.svelte';
  import type { Project } from '../../domain/workspace.ts';

  /** プロジェクトを入れるグループの名前。新しく作るときと、名前を変えるとき（中のもの全部を渡す）。 */
  let { projects, onClose }: { projects: Project[]; onClose: () => void } = $props();
  const t = getTranslate();
  const attempt = getAttempt();
  const workspace = getWorkspace();
  let name = $state(untrack(() => projects[0]?.group ?? ''));

  async function save() {
    for (const { id } of projects) await workspace.groupProject(id, name);
  }
</script>

<Dialog title={t('project-group-title')} submit={t('project-group-submit')} cancel={t('dialog-cancel')} disabled={!name.trim()} run={() => attempt(save)} {onClose}>
  <TextField label={t('project-group-label')} bind:value={name} autofocus required />
</Dialog>
