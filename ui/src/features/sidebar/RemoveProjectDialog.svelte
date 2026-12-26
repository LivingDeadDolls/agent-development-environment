<script lang="ts">
  import { untrack } from 'svelte';
  import { getAttempt, getFiles, getTranslate, getWorkspace } from '../../app/context.ts';
  import Dialog from '../../components/Dialog.svelte';
  import { projectLabel, type Project } from '../../domain/workspace.ts';

  let { project, onClose }: { project: Project; onClose: () => void } = $props();
  const t = getTranslate();
  const attempt = getAttempt();
  const workspace = getWorkspace();
  const tasks = $derived(workspace.board.tasks.filter((task) => task.project === project.id));
  const { port } = getFiles();
  /** 保存していないファイルの数。分からなければ、出さない */
  const unsaved = untrack(() => Promise.all(tasks.map(({ id }) => port.draftPaths(id)))).then((paths) => paths.flat().length, () => 0);
</script>

<Dialog title={t('project-remove-title', { project: projectLabel(project, workspace.board.projects) })} submit={t('project-remove-submit')} working={t('task-removing')} cancel={t('dialog-cancel')} danger run={() => attempt(() => workspace.removeProject(project.id))} {onClose}>
  {t('project-remove-detail', { count: tasks.filter(({ home }) => !home).length })}
  {#await unsaved then count}{#if count}<b>{t('task-remove-unsaved', { count })}</b>{/if}{/await}
</Dialog>
