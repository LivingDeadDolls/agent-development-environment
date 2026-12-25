<script lang="ts">
  import { untrack } from 'svelte';
  import { getAttempt, getPlugins, getProjects, getSettings, getTranslate, getWorkspace } from '../../app/context.ts';
  import ComboField from '../../components/ComboField.svelte';
  import Dialog from '../../components/Dialog.svelte';
  import Disclosure from '../../components/Disclosure.svelte';
  import PickList from '../../components/PickList.svelte';
  import SelectField from '../../components/SelectField.svelte';
  import SwitchField from '../../components/SwitchField.svelte';
  import TextAreaField from '../../components/TextAreaField.svelte';
  import TextField from '../../components/TextField.svelte';
  import { Repositories } from '../../app/repositories.svelte.ts';
  import { worktreeIn } from '../../domain/config.ts';
  import type { PluginHit } from '../../domain/plugin.ts';
  import { projectLabel, type Branch, type Place, type Project } from '../../domain/workspace.ts';
  import AgentOptions from './AgentOptions.svelte';
  import PluginHits from './PluginHits.svelte';

  /** project は、最初に選んでおくもの。 */
  let { project, onClose }: { project: Project; onClose: () => void } = $props();
  const t = getTranslate();
  const attempt = getAttempt();
  const workspace = getWorkspace();
  const plugins = getPlugins();
  const settings = getSettings();

  const projects = getProjects();
  /** null なら、プロジェクトを選ばずに始める */
  let chosen = $state<number | null>(untrack(() => project.id));
  /** 選んだプロジェクトで決めてある、作り方 */
  const usual = $derived(worktreeIn(settings.config, workspace.board.projects.find(({ id }) => id === chosen)?.path ?? ''));
  let worktree = $state(untrack(() => usual.create));
  /** 閉じた後に開くタスク */
  let opening: number | null = null;
  /** 選んだプロジェクトで worktree を作れるか */
  const possible = $derived(chosen === null ? Promise.resolve(false) : workspace.canHaveWorktrees(chosen));
  const starters = $derived(plugins.launchers);
  /** 始めるものの設定のうち、この 1 回だけ変えるもの */
  let options = $state.raw<Record<string, string>>({});
  let optional = $state(false);
  /** 一緒に始めるもの。無効にしたプラグインのものを、前に選んでいることがある */
  const starter = $derived(starters.find(({ command }) => command === workspace.view.now.starter)?.command ?? '');
  const picked = $derived(starters.find(({ command }) => command === starter));
  const { draft } = $derived(workspace);
  /** 渡す指示。渡せないものを選んだら、打ってあっても渡さない */
  const prompt = $derived(picked?.prompt ? draft.prompt : '');

  let detailed = $state(false);
  const repositories = new Repositories(projects.port, () => workspace.board.projects.find(({ id }) => id === chosen)?.path, () => (detailed = true));
  let base = $state('');
  let branch = $state('');
  let fresh = $state(true);
  let branches = $state.raw<Branch[]>([]);
  $effect(() => {
    if (!detailed || chosen === null) return;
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
  /** 続きをするブランチが、もうある worktree（ほかの道具で作ったものなど）。プロジェクトのフォルダなら、断られる */
  const ready = $derived(goingOn && already === undefined && workspace.board.projects.every(({ path }) => path !== from?.folder) ? from?.folder : null);

  function choose(id: number | null) {
    if (id === chosen) return;
    chosen = id;
    // ほかのプロジェクトのブランチは使えない
    [base, branch, fresh, branches] = ['', '', true, []];
    worktree = usual.create;
    options = {};
  }

  function startWith(command: string) {
    workspace.view.change({ starter: command });
    // ほかのプラグインの設定は使えない
    options = {};
  }

  const run = () =>
    attempt(async () => {
      if (already !== undefined && from) return void (opening = from.task);
      // 調べ終わる前に押しても、作れるなら作る
      const { only } = repositories;
      const place: Place = !worktree || !(await possible) ? { kind: 'project' } : goingOn ? { kind: 'existing', branch: base, only } : { kind: 'new', branch, base, only };
      opening = await workspace.addTask(chosen, draft.title, { place, launch: starter ? { command: starter, prompt, with: options } : null });
    });

  function close() {
    onClose();
    if (opening !== null) workspace.task = opening;
  }

  /** ここでは作らずに、選んだもの（Issue など）の、プラグインの画面で続ける。プロジェクトごとの設定（アカウントなど）が効くように、なるべく、選んだプロジェクトのタスクに出す */
  function goOn(plugin: string, { command, args }: PluginHit) {
    const { board, recent } = workspace;
    const own = board.tasks.filter((task) => task.project === chosen && !task.making && task.archived === null).map(({ id }) => id);
    opening = recent.find((id) => own.includes(id)) ?? own[0] ?? workspace.task;
    workspace.draft.title = '';
    close();
    workspace.toTerminal();
    void attempt(() => plugins.port.run(plugin, command, workspace.task, args));
  }
</script>

<Dialog title={t('task-new')} submit={already === undefined ? t('task-create') : t('task-open')} working={t('task-creating')} cancel={t('dialog-cancel')} disabled={worktree && repositories.none} {run} onClose={close}>
  <div class="row">
    <SelectField label={t('task-project')} bind:value={() => chosen, choose} options={[...workspace.board.projects.map((p) => ({ value: p.id as number | null, label: projectLabel(p, workspace.board.projects) })), { value: null, label: t('project-none') }]} />
    {#if starters.length}
      <SelectField label={t('task-agent')} bind:value={() => starter, startWith} options={[{ value: '', label: t('task-agent-none') }, ...starters.map(({ command, title, chat }) => ({ value: command, label: chat ? t('task-agent-chat', { agent: title }) : title }))]} />
    {/if}
  </div>
  <TextField label={t('task-title')} bind:value={workspace.draft.title} autofocus placeholder={picked?.prompt ? t('task-title-from-prompt') : t('task-title-example')} />
  <!-- プラグインの画面は、開いているタスクの中に出る -->
  {#if chosen !== null && workspace.task !== null}<PluginHits query={workspace.draft.title} project={chosen} onPick={goOn} />{/if}
  {#if picked?.prompt}<TextAreaField label={t('task-prompt')} bind:value={workspace.draft.prompt} placeholder={t('task-prompt-example')} />{/if}
  {#if picked?.optional}
    <Disclosure label={t('task-agent-options')} bind:open={optional}><AgentOptions plugin={picked.plugin} project={chosen} bind:chosen={options} /></Disclosure>
  {/if}
  {#await possible then can}
    {#if can}
      <SwitchField label={t('task-worktree')} bind:checked={worktree} />
      {#if worktree}
        <Disclosure label={t('task-details')} bind:open={detailed}>
          <div class="row">
            <ComboField label={t('task-base')} bind:value={base} placeholder={usual.base || t('task-base-example')} options={branches.map(({ name, folder, task }) => ({ value: name, detail: titleOf(task) ?? folder?.split('/').at(-1) }))} />
            {#if !goingOn}<TextField label={t('task-branch')} bind:value={branch} placeholder={t('task-branch-example')} />{/if}
          </div>
          {#if from}<SwitchField label={t('task-branch-new')} bind:checked={fresh} />{/if}
          {#if repositories.all.length}
            <p>{t('task-repositories')}</p>
            <div class="list"><PickList label={t('task-repositories')} picks={repositories.picks} many bind:chosen={repositories.using} /></div>
          {/if}
          {#if already !== undefined}<p>{t('task-branch-used', { task: already })}</p>{:else if ready}<p>{t('task-branch-ready', { folder: ready })}</p>{/if}
        </Disclosure>
      {/if}
    {/if}
  {/await}
</Dialog>

<style>
  .list {
    overflow-y: auto;
    max-height: 30vh;
  }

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
