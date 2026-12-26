<script lang="ts">
  import { untrack } from 'svelte';
  import { getAttempt, getPlugins, getSettings, getTranslate, getWorkspace } from '../../app/context.ts';
  import ComboField from '../../components/ComboField.svelte';
  import { BranchList } from '../../app/branch-list.svelte.ts';
  import Button from '../../components/Button.svelte';
  import Dialog from '../../components/Dialog.svelte';
  import SelectField from '../../components/SelectField.svelte';
  import TextAreaField from '../../components/TextAreaField.svelte';
  import TextField from '../../components/TextField.svelte';
  import type { PluginChoice, PluginSetting } from '../../domain/plugin.ts';
  import { projectLabel, type Place, type Project } from '../../domain/workspace.ts';

  /** project は、最初に選んでおくもの。 */
  let { project, onClose }: { project: Project; onClose: () => void } = $props();
  const t = getTranslate();
  const attempt = getAttempt();
  const workspace = getWorkspace();
  const plugins = getPlugins();
  const settings = getSettings();

  let chosen = $state(untrack(() => project.id));
  let worktree = $state(true);
  /** 閉じた後に開くタスク */
  let opening: number | null = null;
  /** 選んだプロジェクトで worktree を作れるか */
  const possible = $derived(workspace.canHaveWorktrees(chosen));
  const starters = $derived(plugins.starters);
  /** 一緒に始めるもの。無効にしたプラグインのものを、前に選んでいることがある */
  const starter = $derived(starters.find(({ command }) => command === workspace.view.now.starter)?.command ?? '');
  const { draft } = $derived(workspace);
  const named = $derived(draft.title.trim() !== '' || (starter !== '' && draft.prompt.trim() !== ''));

  /** 設定で決めてある、このプロジェクトの起点 */
  const usual = $derived(settings.config.projects?.[workspace.board.projects.find(({ id }) => id === chosen)?.path ?? '']?.base);
  let base = $state('');
  let folder = $state('');
  let branch = $state('');
  let fresh = $state(true);
  const branches = new BranchList(workspace);
  /** 名前を生成できるプラグイン */
  let namers = $state.raw<string[]>([]);
  $effect(() => {
    const asked = chosen;
    untrack(() => void branches.load(asked));
    void plugins.port.namers(asked).then(
      (all) => {
        if (asked === chosen) namers = all;
      },
      () => {},
    );
  });
  /** 生成を頼むもの。選んだエージェントができなければ、先に有効にしたもの */
  const namer = $derived(plugins.all.find(({ id }) => id === (namers.find((one) => starter.startsWith(`${one}.`)) ?? namers[0])));

  /** エージェントと一緒に選べる設定 */
  const agent = $derived(starters.find(({ command }) => command === starter));
  /** ここで選んだ値。この起動だけで使う。選ぶまでは、設定のとおり */
  let picked = $state.raw<Record<string, string>>({});
  /** 聞いた選択肢 */
  let found = $state.raw<Record<string, PluginChoice[]>>({});
  const nameOf = (key: string) => `${chosen}.${starter}.${key}`;
  const valueOf = ({ key, own, value }: PluginSetting) => picked[key] ?? found[nameOf(key)]?.find(({ selected }) => selected)?.value ?? String(own ?? value);
  function optionsOf(option: PluginSetting) {
    const all = found[nameOf(option.key)]?.map(({ value, title, label }) => ({ value, label: label ?? (title || t('settings-none')) })) ?? option.choices.map((value) => ({ value, label: value || t('settings-none') }));
    // 一覧に無い値を設定してあっても、何で動くかは見せる
    const now = valueOf(option);
    return all.some(({ value }) => value === now) ? all : [...all, { value: now, label: now || t('settings-none') }];
  }
  // 選べる effort は、選んだモデルで変わるので、選ぶたびに聞く。聞けなければ、宣言に書いてあるもののまま
  $effect(() => {
    if (!agent) return;
    let current = true;
    for (const option of agent.options) {
      const name = nameOf(option.key);
      plugins.port.choices(agent.plugin, option.key, chosen, picked).then(
        (all) => {
          if (!current) return;
          const now = untrack(() => valueOf(option));
          const has = (list?: PluginChoice[]) => list?.some(({ value }) => value === now);
          // 選んだモデルに無い effort は、指定なしにする
          if (untrack(() => has(found[name])) && !has(all)) picked = { ...untrack(() => picked), [option.key]: '' };
          found = { ...untrack(() => found), [name]: all };
        },
        () => {},
      );
    }
    return () => (current = false);
  });

  let generating = $state(false);
  let failure = $state<string | null>(null);
  async function generate() {
    if (!namer) return;
    const asked = chosen;
    generating = true;
    failure = await attempt(async () => {
      const names = await plugins.port.generateNames(asked, namer.id, draft.title);
      if (asked === chosen) [folder, branch] = [names.worktree, names.branch];
    });
    generating = false;
  }
  /** 起点に選んだ、今あるブランチ。コミットを打ち込んだときは無い */
  const from = $derived(branches.all.find(({ name }) => name === base.trim()));
  const goingOn = $derived(!fresh && from !== undefined);
  const titleOf = (task: number | null) => workspace.board.tasks.find(({ id }) => id === task)?.title;
  /** 続きをするブランチで、もう作業しているタスク */
  const already = $derived(goingOn ? titleOf(from?.task ?? null) : undefined);

  function choose(id: number) {
    if (id === chosen) return;
    chosen = id;
    // ほかのプロジェクトのブランチは使えない
    [base, folder, branch, fresh, namers, failure, picked] = ['', '', '', true, [], null, {}];
  }

  const run = () =>
    attempt(async () => {
      if (already !== undefined && from) return void (opening = from.task);
      // 調べ終わる前に押しても、作れるなら作る
      const place: Place = !worktree || !(await possible) ? { kind: 'project' } : goingOn ? { kind: 'existing', branch: base, folder } : { kind: 'new', branch, base, folder };
      opening = await workspace.addTask(chosen, draft.title, { place, launch: agent ? { command: starter, prompt: draft.prompt, settings: Object.fromEntries(agent.options.map((option) => [option.key, valueOf(option)])) } : null });
    });

  function close() {
    onClose();
    if (opening !== null) workspace.task = opening;
  }
</script>

<Dialog title={t('task-new')} submit={already === undefined ? t('task-create') : t('task-open')} working={t('task-creating')} cancel={t('dialog-cancel')} disabled={!named && already === undefined} {run} onClose={close}>
  <div class="row">
    <SelectField label={t('task-project')} bind:value={() => chosen, choose} options={workspace.board.projects.map((p) => ({ value: p.id, label: projectLabel(p, workspace.board.projects), icon: { project: p.name, image: workspace.images[p.id] ?? null } }))} />
    {#await possible then can}
      {#if can && worktree}
        <ComboField label={t('task-base')} icon="branch" bind:value={base} placeholder={usual ? t('task-base-usual', { branch: usual }) : t('task-base-example')} note={branches.state === 'fetching' ? t('task-base-fetching') : branches.state === 'stale' ? t('task-base-stale') : undefined} onopen={() => void branches.refresh()} options={branches.all.map(({ name, folder, task }) => ({ value: name, detail: titleOf(task) ?? folder?.split('/').at(-1) }))} />
      {/if}
    {/await}
  </div>
  <TextField label={t('task-title')} bind:value={workspace.draft.title} autofocus placeholder={starter ? t('task-title-from-prompt') : t('task-title-example')} />
  {#await possible then can}
    {#if can}
      <div class="row">
        <SelectField label={t('task-place')} bind:value={worktree} options={[{ value: true, label: t('task-place-worktree'), icon: 'folder-plus' }, { value: false, label: t('task-place-project'), icon: 'folder' }]} />
        {#if worktree && from}
          <SelectField label={t('task-branch-use')} bind:value={fresh} options={[{ value: true, label: t('task-branch-new'), icon: 'plus' }, { value: false, label: t('task-branch-existing', { branch: from.name }), icon: 'branch' }]} />
        {/if}
      </div>
      {#if worktree}
        <div class="names">
          <div class="row">
            <TextField label={t('task-folder')} icon="folder" bind:value={folder} placeholder={t('task-name-example')} disabled={generating} />
            {#if !goingOn}<TextField label={t('task-branch')} icon="branch" bind:value={branch} placeholder={t('task-name-example')} disabled={generating} />{/if}
          </div>
          {#if namer}
            <div class="generate">
              <Button label={generating ? t('task-names-generating') : t('task-names-generate')} icon="sparkles" size="small" disabled={generating || !draft.title.trim()} data-tooltip={t('task-names-by', { name: namer.name })} onclick={generate} />
            </div>
          {/if}
        </div>
        {#if failure}<p class="failure" role="alert">{failure}</p>{/if}
        {#if already !== undefined}<p>{t('task-branch-used', { task: already })}</p>{/if}
      {/if}
    {/if}
  {/await}
  {#if starters.length}
    <div class="row">
      <SelectField
        label={t('task-agent')}
        bind:value={
          () => starter,
          (command) => {
            workspace.view.change({ starter: command });
            picked = {};
          }
        }
        options={[{ value: '', label: t('task-agent-none'), icon: 'terminal' }, ...starters.map(({ command, title, icon }) => ({ value: command, label: title, icon: icon ? { image: icon } : ('plug' as const) }))]}
      />
      {#each agent?.options ?? [] as option (option.key)}
        <SelectField label={option.title} bind:value={() => valueOf(option), (value) => (picked = { ...picked, [option.key]: value })} options={optionsOf(option)} />
      {/each}
    </div>
  {/if}
  {#if starter}<TextAreaField label={t('task-prompt')} bind:value={workspace.draft.prompt} placeholder={t('task-prompt-example')} />{/if}
</Dialog>

<style>
  .row {
    display: grid;
    grid-auto-columns: minmax(0, 1fr);
    grid-auto-flow: column;
    gap: var(--space-3);
  }

  .names {
    position: relative;
  }

  /* 右の欄の見出しと同じ行に置く */
  .generate {
    position: absolute;
    top: -7px;
    right: 0;
  }

  .failure {
    color: var(--err);
  }

  p {
    margin: 0;
    color: var(--muted);
    font-size: var(--text-m);
    overflow-wrap: anywhere;
  }
</style>
