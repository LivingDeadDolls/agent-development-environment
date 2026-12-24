<script lang="ts">
  import { untrack } from 'svelte';
  import { getAttempt, getTranslate, getWorkspace } from '../../app/context.ts';
  import Dialog from '../../components/Dialog.svelte';
  import SelectField from '../../components/SelectField.svelte';
  import TextField from '../../components/TextField.svelte';
  import { projectLabel, type Project } from '../../domain/workspace.ts';

  /** project は、最初に選んでおくもの。onCreate は、作ったタスクを開く前に呼ばれる */
  let { project, onCreate, onClose }: { project: Project; onCreate: (project: number) => void; onClose: () => void } = $props();
  const t = getTranslate();
  const attempt = getAttempt();
  const workspace = getWorkspace();

  let title = $state('');
  let chosen = $state(untrack(() => project.id));
  let created: number | null = null;

  const run = () => attempt(async () => (created = await workspace.addTask(chosen, title)));

  function close() {
    if (created !== null) {
      onCreate(chosen);
      workspace.task = created;
    }
    onClose();
  }
</script>

<Dialog title={t('task-new')} submit={t('task-create')} cancel={t('dialog-cancel')} disabled={!title.trim()} {run} onClose={close}>
  <SelectField label={t('task-project')} bind:value={chosen} options={workspace.board.projects.map((p) => ({ value: p.id, label: projectLabel(p, workspace.board.projects) }))} />
  <TextField label={t('task-title')} bind:value={title} autofocus placeholder={t('task-title-example')} required />
</Dialog>
