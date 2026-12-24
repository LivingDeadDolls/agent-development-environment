<script lang="ts">
  import { untrack } from 'svelte';
  import { getAttempt, getFiles, getTranslate, getWorkspace } from '../../app/context.ts';
  import Dialog from '../../components/Dialog.svelte';
  import SwitchField from '../../components/SwitchField.svelte';
  import type { Task } from '../../domain/workspace.ts';

  let { task, onClose }: { task: Task; onClose: () => void } = $props();
  const t = getTranslate();
  const attempt = getAttempt();
  const workspace = getWorkspace();
  /** 保存していないファイルの数。分からなければ、出さない */
  const unsaved = untrack(() => getFiles().port.draftPaths(task.id)).then((paths) => paths.length, () => 0);
  /** worktree も消す */
  let both = $state(true);
</script>

<Dialog title={t('task-remove-title', { task: task.title })} submit={t('task-remove-submit')} working={t('task-removing')} cancel={t('dialog-cancel')} danger run={() => attempt(() => workspace.removeTask(task.id, !both))} {onClose}>
  {t(task.folder !== null && both ? 'task-remove-worktree-detail' : 'task-remove-detail')}
  {#await unsaved then count}{#if count}<b>{t('task-remove-unsaved', { count })}</b>{/if}{/await}
  {#if task.folder !== null}<SwitchField label={t('task-remove-worktree')} bind:checked={both} />{/if}
</Dialog>
