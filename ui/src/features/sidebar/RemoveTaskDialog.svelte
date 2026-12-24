<script lang="ts">
  import { untrack } from 'svelte';
  import { getAttempt, getFiles, getTranslate, getWorkspace } from '../../app/context.ts';
  import Dialog from '../../components/Dialog.svelte';
  import SwitchField from '../../components/SwitchField.svelte';
  import type { Task } from '../../domain/workspace.ts';

  let { tasks, onClose }: { tasks: Task[]; onClose: () => void } = $props();
  const t = getTranslate();
  const attempt = getAttempt();
  const workspace = getWorkspace();
  /** 保存していないファイルの数。分からなければ、出さない */
  const unsaved = untrack(() => Promise.all(tasks.map(({ id }) => getFiles().port.draftPaths(id)))).then((paths) => paths.flat().length, () => 0);
  /** worktree も消す */
  let both = $state(true);
  const own = $derived(tasks.some(({ folder }) => folder !== null));

  /** 途中で断られたら（worktree に変更が残っているなど）、そこで止める。消したものは、もう一覧に無い */
  async function remove() {
    for (const { id } of tasks) if (workspace.board.tasks.some((task) => task.id === id)) await workspace.removeTask(id, !both);
  }
</script>

<Dialog title={t('task-remove-title', { count: tasks.length, task: tasks[0].title })} submit={t('task-remove-submit')} working={t('task-removing')} cancel={t('dialog-cancel')} danger run={() => attempt(remove)} {onClose}>
  {t(own && both ? 'task-remove-worktree-detail' : 'task-remove-detail')}
  {#await unsaved then count}{#if count}<b>{t('task-remove-unsaved', { count })}</b>{/if}{/await}
  {#if own}<SwitchField label={t('task-remove-worktree')} bind:checked={both} />{/if}
</Dialog>
