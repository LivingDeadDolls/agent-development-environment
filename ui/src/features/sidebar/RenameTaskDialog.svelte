<script lang="ts">
  import { untrack } from 'svelte';
  import { getAttempt, getTranslate, getWorkspace } from '../../app/context.ts';
  import Dialog from '../../components/Dialog.svelte';
  import TextField from '../../components/TextField.svelte';
  import type { Task } from '../../domain/workspace.ts';

  let { task, onClose }: { task: Task; onClose: () => void } = $props();
  const t = getTranslate();
  const attempt = getAttempt();
  const workspace = getWorkspace();

  let title = $state(untrack(() => task.title));
</script>

<Dialog title={t('task-rename-title')} submit={t('task-rename-submit')} cancel={t('dialog-cancel')} disabled={!title.trim()} run={() => attempt(() => workspace.renameTask(task.id, title))} {onClose}>
  <TextField label={t('task-title')} bind:value={title} required />
</Dialog>
