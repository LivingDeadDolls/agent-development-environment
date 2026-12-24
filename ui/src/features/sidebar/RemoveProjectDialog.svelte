<script lang="ts">
  import { getAttempt, getTranslate, getWorkspace } from '../../app/context.ts';
  import Dialog from '../../components/Dialog.svelte';
  import { projectLabel, type Project } from '../../domain/workspace.ts';

  let { project, onClose }: { project: Project; onClose: () => void } = $props();
  const t = getTranslate();
  const attempt = getAttempt();
  const workspace = getWorkspace();
  const count = $derived(workspace.board.tasks.filter((task) => task.project === project.id).length);
</script>

<Dialog title={t('project-remove-title', { project: projectLabel(project, workspace.board.projects) })} submit={t('project-remove-submit')} working={t('task-removing')} cancel={t('dialog-cancel')} danger run={() => attempt(() => workspace.removeProject(project.id))} {onClose}>
  {t('project-remove-detail', { count })}
</Dialog>
