<script lang="ts">
  import { getFormat, getTranslate, getWorkspace } from '../../app/context.ts';
  import { toMessage } from '../../app/to-message.ts';
  import Dialog from '../../components/Dialog.svelte';
  import TextField from '../../components/TextField.svelte';
  import type { Project } from '../../domain/workspace.ts';

  let { project, onClose }: { project: Project; onClose: () => void } = $props();
  const t = getTranslate();
  const format = getFormat();
  const workspace = getWorkspace();

  let title = $state('');
  let created: number | null = null;

  async function run() {
    try {
      created = await workspace.addTask(project.id, title);
      return null;
    } catch (e) {
      const { key, args } = toMessage(e);
      return format(key, args);
    }
  }

  function close() {
    if (created !== null) workspace.task = created;
    onClose();
  }
</script>

<Dialog title={t('task-new', { project: project.name })} submit={t('task-create')} cancel={t('dialog-cancel')} disabled={!title.trim()} {run} onClose={close}>
  <TextField label={t('task-title')} bind:value={title} placeholder={t('task-title-example')} required />
</Dialog>
