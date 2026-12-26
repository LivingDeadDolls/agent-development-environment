<script lang="ts">
  import { untrack } from 'svelte';
  import { getAttempt, getTranslate, getWorkspace } from '../../app/context.ts';
  import Dialog from '../../components/Dialog.svelte';
  import SelectField from '../../components/SelectField.svelte';
  import SwitchField from '../../components/SwitchField.svelte';
  import TextField from '../../components/TextField.svelte';
  import { projectLabels, type Project } from '../../domain/workspace.ts';

  /** project と title は、最初に入れておくもの。onCreate は、作ったタスクを開く前に呼ばれる */
  let { project, title = '', onCreate, onClose }: { project: Project; title?: string; onCreate: (project: number) => void; onClose: () => void } = $props();
  const t = getTranslate();
  const attempt = getAttempt();
  const workspace = getWorkspace();
  const projects = $derived(workspace.board.projects);
  const labels = $derived(projectLabels(projects));

  let chosen = $state(untrack(() => project.id));
  let worktree = $state(true);
  let branch = $state('');
  let created: { project: number; task: number } | null = null;
  /** 選んだプロジェクトで worktree を作れるか */
  const possible = $derived(workspace.canHaveWorktrees(chosen));

  // 調べ終わる前に押しても、作れるなら作る
  const run = () => attempt(async () => {
    const project = chosen;
    const name = worktree ? branch : null;
    created = { project, task: await workspace.addTask(project, title, name !== null && (await possible) ? name : null) };
  });

  function close() {
    if (created !== null) {
      onCreate(created.project);
      workspace.task = created.task;
    }
    onClose();
  }
</script>

<Dialog title={t('task-new')} submit={t('task-create')} working={t('task-creating')} cancel={t('dialog-cancel')} disabled={!title.trim()} {run} onClose={close}>
  {#snippet children(busy)}
    <SelectField label={t('task-project')} bind:value={chosen} disabled={busy} options={projects.map(({ id }) => ({ value: id, label: labels.get(id)! }))} />
    <TextField label={t('task-title')} bind:value={title} disabled={busy} autofocus placeholder={t('task-title-example')} required />
    {#await possible then can}
      {#if can}
        <SwitchField label={t('task-worktree')} bind:checked={worktree} disabled={busy} />
        {#if worktree}<TextField label={t('task-branch')} bind:value={branch} disabled={busy} placeholder={t('task-branch-example')} />{/if}
      {/if}
    {/await}
  {/snippet}
</Dialog>
