<script lang="ts">
  import { getAttempt, getTranslate, getWorkspace } from '../../app/context.ts';
  import Dialog from '../../components/Dialog.svelte';
  import TextField from '../../components/TextField.svelte';
  import type { Project } from '../../domain/workspace.ts';

  /** onCreate は、作ったタスクを開く前に呼ばれる */
  let { project, onCreate, onClose }: { project: Project; onCreate: (project: number) => void; onClose: () => void } = $props();
  const t = getTranslate();
  const attempt = getAttempt();
  const workspace = getWorkspace();

  let title = $state('');
  let created: number | null = null;

  const run = () => attempt(async () => (created = await workspace.addTask(project.id, title)));

  function close() {
    if (created !== null) {
      onCreate(project.id);
      workspace.task = created;
    }
    onClose();
  }
</script>

<Dialog title={t('task-new', { project: project.name })} submit={t('task-create')} cancel={t('dialog-cancel')} disabled={!title.trim()} {run} onClose={close}>
  <TextField label={t('task-title')} bind:value={title} placeholder={t('task-title-example')} required />
</Dialog>
