<script lang="ts">
  import { getAttempt, getTranslate, getWorkspace } from '../../app/context.ts';
  import Dialog from '../../components/Dialog.svelte';
  import SwitchField from '../../components/SwitchField.svelte';
  import type { Task } from '../../domain/workspace.ts';

  let { task, onClose }: { task: Task; onClose: () => void } = $props();
  const t = getTranslate();
  const attempt = getAttempt();
  const workspace = getWorkspace();
  /** worktree も消す */
  let both = $state(true);
</script>

<Dialog title={t('task-remove-title', { task: task.title })} submit={t('task-remove-submit')} working={t('task-removing')} cancel={t('dialog-cancel')} danger run={() => attempt(() => workspace.removeTask(task.id, !both))} {onClose}>
  {t(task.folder !== null && both ? 'task-remove-worktree-detail' : 'task-remove-detail')}
  {#if task.folder !== null}<SwitchField label={t('task-remove-worktree')} bind:checked={both} />{/if}
</Dialog>
