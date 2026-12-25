<script lang="ts">
  import { getAttempt, getTranslate, getWorkspace } from '../../app/context.ts';
  import { listed } from '../../app/listed.ts';
  import Dialog from '../../components/Dialog.svelte';
  import type { Task } from '../../domain/workspace.ts';

  /** 中のターミナルを止めてよいかの確認。programs は、今動いているもの。 */
  let { tasks, programs, onClose }: { tasks: Task[]; programs: string[]; onClose: () => void } = $props();
  const t = getTranslate();
  const attempt = getAttempt();
  const workspace = getWorkspace();
</script>

<Dialog title={t('task-stop-title', { count: tasks.length, task: tasks[0].title })} submit={t('task-stop-submit')} cancel={t('dialog-cancel')} danger run={() => attempt(() => workspace.stopTasks(tasks.map(({ id }) => id)))} {onClose}>
  {t('task-stop-detail')}
  {#if programs.length}<b>{t('task-running', { programs: listed(programs) })}</b>{/if}
</Dialog>

<style>
  b {
    font-weight: 600;
  }
</style>
