<script lang="ts">
  import { untrack } from 'svelte';
  import { getAttempt, getPlugins, getTranslate, getWorkspace } from '../../app/context.ts';
  import ComboField from '../../components/ComboField.svelte';
  import Dialog from '../../components/Dialog.svelte';
  import Disclosure from '../../components/Disclosure.svelte';
  import SelectField from '../../components/SelectField.svelte';
  import SwitchField from '../../components/SwitchField.svelte';
  import TextAreaField from '../../components/TextAreaField.svelte';
  import TextField from '../../components/TextField.svelte';
  import { projectLabel, type Branch, type Place, type Project } from '../../domain/workspace.ts';
  import { startersOf } from './starters.ts';

  /** project は、最初に選んでおくもの。 */
  let { project, onClose }: { project: Project; onClose: () => void } = $props();
  const t = getTranslate();
  const attempt = getAttempt();
  const workspace = getWorkspace();
  const plugins = getPlugins();

  let chosen = $state(untrack(() => project.id));
  let worktree = $state(true);
  /** 閉じた後に開くタスク */
  let opening: number | null = null;
  /** 選んだプロジェクトで worktree を作れるか */
  const possible = $derived(workspace.canHaveWorktrees(chosen));
  const starters = $derived(startersOf(t, plugins));
  /** 一緒に始めるもの。無効にしたプラグインのものを、前に選んでいることがある */
  const starter = $derived(starters.find(({ command }) => command === workspace.view.now.starter)?.command ?? '');
  const { draft } = $derived(workspace);
  const named = $derived(draft.title.trim() !== '' || (starter !== '' && draft.prompt.trim() !== ''));

  let detailed = $state(false);
  let base = $state('');
  let branch = $state('');
  let fresh = $state(true);
  let branches = $state.raw<Branch[]>([]);
  $effect(() => {
    if (!detailed) return;
    const asked = chosen;
    void workspace.branches(asked).then((all) => {
      if (asked === chosen) branches = all;
    });
  });
  /** 起点に選んだ、今あるブランチ。コミットを打ち込んだときは無い */
  const from = $derived(branches.find(({ name }) => name === base.trim()));
  const goingOn = $derived(!fresh && from !== undefined);
  const titleOf = (task: number | null) => workspace.board.tasks.find(({ id }) => id === task)?.title;
  /** 続きをするブランチで、もう作業しているタスク */
  const already = $derived(goingOn ? titleOf(from?.task ?? null) : undefined);

  function choose(id: number) {
    if (id === chosen) return;
    chosen = id;
    // ほかのプロジェクトのブランチは使えない
    [base, branch, fresh, branches] = ['', '', true, []];
  }

  const run = () =>
    attempt(async () => {
      if (already !== undefined && from) return void (opening = from.task);
      // 調べ終わる前に押しても、作れるなら作る
      const place: Place = !worktree || !(await possible) ? { kind: 'project' } : goingOn ? { kind: 'existing', branch: base } : { kind: 'new', branch, base };
      opening = await workspace.addTask(chosen, draft.title, { place, launch: starter ? { command: starter, prompt: draft.prompt } : null });
    });

  function close() {
    onClose();
    if (opening !== null) workspace.task = opening;
  }
</script>

<Dialog title={t('task-new')} submit={already === undefined ? t('task-create') : t('task-open')} working={t('task-creating')} cancel={t('dialog-cancel')} disabled={!named && already === undefined} {run} onClose={close}>
  <div class="row">
    <SelectField label={t('task-project')} bind:value={() => chosen, choose} options={workspace.board.projects.map((p) => ({ value: p.id, label: projectLabel(p, workspace.board.projects) }))} />
    {#if starters.length}
      <SelectField label={t('task-agent')} bind:value={() => starter, (command) => workspace.view.change({ starter: command })} options={[{ value: '', label: t('task-agent-none') }, ...starters.map(({ command, title }) => ({ value: command, label: title }))]} />
    {/if}
  </div>
  <TextField label={t('task-title')} bind:value={workspace.draft.title} autofocus placeholder={starter ? t('task-title-from-prompt') : t('task-title-example')} />
  {#if starter}<TextAreaField label={t('task-prompt')} bind:value={workspace.draft.prompt} placeholder={t('task-prompt-example')} />{/if}
  {#await possible then can}
    {#if can}
      <SwitchField label={t('task-worktree')} bind:checked={worktree} />
      {#if worktree}
        <Disclosure label={t('task-details')} bind:open={detailed}>
          <div class="row">
            <ComboField label={t('task-base')} bind:value={base} placeholder={t('task-base-example')} options={branches.map(({ name, folder, task }) => ({ value: name, detail: titleOf(task) ?? folder?.split('/').at(-1) }))} />
            {#if !goingOn}<TextField label={t('task-branch')} bind:value={branch} placeholder={t('task-branch-example')} />{/if}
          </div>
          {#if from}<SwitchField label={t('task-branch-new')} bind:checked={fresh} />{/if}
          {#if already !== undefined}<p>{t('task-branch-used', { task: already })}</p>{/if}
        </Disclosure>
      {/if}
    {/if}
  {/await}
</Dialog>

<style>
  .row {
    display: grid;
    grid-auto-columns: minmax(0, 1fr);
    grid-auto-flow: column;
    gap: var(--space-3);
  }

  p {
    margin: 0;
    color: var(--muted);
    font-size: var(--text-m);
    overflow-wrap: anywhere;
  }
</style>
