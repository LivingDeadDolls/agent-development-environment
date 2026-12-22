<script lang="ts">
  import { getAttempt, getTranslate, getWorkspace } from '../../app/context.ts';
  import Dialog from '../../components/Dialog.svelte';
  import type { Task } from '../../domain/workspace.ts';

  let { task, onClose }: { task: Task; onClose: () => void } = $props();
  const t = getTranslate();
  const attempt = getAttempt();
  const workspace = getWorkspace();
</script>

<Dialog title={t('task-remove-title', { task: task.title })} submit={t('task-remove-submit')} cancel={t('dialog-cancel')} danger run={() => attempt(() => workspace.removeTask(task.id))} {onClose}>
  {t('task-remove-detail')}
</Dialog>
