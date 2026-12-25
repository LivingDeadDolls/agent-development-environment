<script lang="ts">
  import { onMount } from 'svelte';
  import { getAttempt, getProjects, getSettings, getTranslate, getWorkspace } from '../../app/context.ts';
  import { Repositories } from '../../app/repositories.svelte.ts';
  import ComboField from '../../components/ComboField.svelte';
  import Dialog from '../../components/Dialog.svelte';
  import PickList from '../../components/PickList.svelte';
  import TextField from '../../components/TextField.svelte';
  import { worktreeIn } from '../../domain/config.ts';
  import type { Branch, Task } from '../../domain/workspace.ts';

  /** プロジェクトのフォルダで作業しているタスクを、新しい worktree に移す。 */
  let { task, onClose }: { task: Task; onClose: () => void } = $props();
  const t = getTranslate();
  const attempt = getAttempt();
  const workspace = getWorkspace();
  const settings = getSettings();
  const path = $derived(workspace.board.projects.find(({ id }) => id === task.project)?.path);
  const usual = $derived(worktreeIn(settings.config, path ?? ''));
  const repositories = new Repositories(getProjects().port, () => path, () => {});
  let base = $state('');
  let branch = $state('');
  let branches = $state.raw<Branch[]>([]);
  onMount(async () => void (branches = await workspace.branches(task.project)));

  let stopped = false;
  async function run(): Promise<string | null> {
    const error = await attempt(() => workspace.moveOut(task.id, { kind: 'new', branch, base, only: repositories.only }));
    return stopped ? null : error;
  }
  function stop() {
    stopped = true;
    void workspace.port.stopMoving(task.id);
  }
</script>

<Dialog title={t('task-move-out-title', { task: task.title })} submit={t('task-move-out-submit')} working={t('task-creating')} cancel={t('dialog-cancel')} disabled={repositories.none} {run} {stop} {onClose}>
  <p>{t('task-move-out-detail')}</p>
  <div class="row">
    <ComboField label={t('task-base')} bind:value={base} placeholder={usual.base || t('task-base-example')} options={branches.map(({ name }) => ({ value: name }))} />
    <TextField label={t('task-branch')} bind:value={branch} placeholder={t('task-branch-example')} />
  </div>
  {#if repositories.all.length}
    <p>{t('task-repositories')}</p>
    <div class="list"><PickList label={t('task-repositories')} picks={repositories.picks} many bind:chosen={repositories.using} /></div>
  {/if}
</Dialog>

<style>
  .list {
    overflow-y: auto;
    max-height: 30vh;
  }

  .row {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: var(--space-3);
  }

  p {
    margin: 0;
    color: var(--muted);
    font-size: var(--text-m);
  }
</style>
