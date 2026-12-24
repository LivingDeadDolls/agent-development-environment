<script lang="ts">
  import { untrack } from 'svelte';
  import { getAttempt, getTranslate, getWorkspace } from '../../app/context.ts';
  import Dialog from '../../components/Dialog.svelte';
  import SelectField from '../../components/SelectField.svelte';
  import SwitchField from '../../components/SwitchField.svelte';
  import TextField from '../../components/TextField.svelte';
  import { projectLabel, type Project } from '../../domain/workspace.ts';

  /** project と title は、最初に入れておくもの。onCreate は、作ったタスクを開く前に呼ばれる */
  let { project, title = '', onCreate, onClose }: { project: Project; title?: string; onCreate: (project: number) => void; onClose: () => void } = $props();
  const t = getTranslate();
  const attempt = getAttempt();
  const workspace = getWorkspace();

  let chosen = $state(untrack(() => project.id));
  let worktree = $state(true);
  let branch = $state('');
  let creating = $state(false);
  let created: number | null = null;
  /** 選んだプロジェクトで worktree を作れるか */
  const possible = $derived(workspace.canHaveWorktrees(chosen));

  async function run() {
    creating = true;
    // 調べ終わる前に押しても、作れるなら作る
    const failed = await attempt(async () => (created = await workspace.addTask(chosen, title, worktree && (await possible) ? branch : null)));
    creating = false;
    return failed;
  }

  function close() {
    if (created !== null) {
      onCreate(chosen);
      workspace.task = created;
    }
    onClose();
  }
</script>

<Dialog title={t('task-new')} submit={creating ? t('task-creating') : t('task-create')} cancel={t('dialog-cancel')} disabled={!title.trim()} {run} onClose={close}>
  <SelectField label={t('task-project')} bind:value={chosen} options={workspace.board.projects.map((p) => ({ value: p.id, label: projectLabel(p, workspace.board.projects) }))} />
  <TextField label={t('task-title')} bind:value={title} autofocus placeholder={t('task-title-example')} required />
  {#await possible then can}
    {#if can}
      <SwitchField label={t('task-worktree')} bind:checked={worktree} />
      {#if worktree}<TextField label={t('task-branch')} bind:value={branch} placeholder={t('task-branch-example')} />{/if}
    {/if}
  {/await}
</Dialog>
