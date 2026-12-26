<script lang="ts">
  import { untrack } from 'svelte';
  import { toMessage } from '../../app/to-message.ts';
  import { getAttempt, getPlugins, getSettings, getTranslate, getWorkspace } from '../../app/context.ts';
  import ComboField from '../../components/ComboField.svelte';
  import { BranchList } from '../../app/branch-list.svelte.ts';
  import Button from '../../components/Button.svelte';
  import Dialog from '../../components/Dialog.svelte';
  import IconButton from '../../components/IconButton.svelte';
  import ItemIcon from '../../components/ItemIcon.svelte';
  import SegmentField from '../../components/SegmentField.svelte';
  import SelectField from '../../components/SelectField.svelte';
  import TextField from '../../components/TextField.svelte';
  import type { PluginChoice, PluginSetting } from '../../domain/plugin.ts';
  import { projectLabel, type Place, type Project } from '../../domain/workspace.ts';
  import ImportDialog from './ImportDialog.svelte';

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
  const named = $derived(draft.title.trim() !== '');

  /** 取り込むものを選んでいるプラグイン */
  let importing = $state.raw<(typeof plugins.importers)[number] | null>(null);
  /** できたタスクに紐付けるもの。取り込んだ後で、プラグインをオフにしたら使えない */
  const link = $derived(draft.link?.project === chosen && plugins.importers.some(({ plugin }) => plugin === draft.link?.plugin) ? draft.link : null);

  /** タスクを動かす所。まだ、この Mac だけ */
  // shortcut: SSH の接続先を登録できるようになったら、ここに並べて、addTask に渡す
  let target = $state('');

  /** 起点。初めに、いつもの起点（usual）を入れておく */
  let base = $state('');
  /** いつもの起点。設定で決めてあるもの、無ければ既定のブランチ */
  let usual = $state('');
  let folder = $state('');
  let branch = $state('');
  let fresh = $state(true);
  const branches = new BranchList(workspace);
  // 名前を決めている間に、裏で用意しておく。起点を打っている途中のものでは、用意しない
  $effect(() => {
    const [project, from] = [chosen, base.trim()];
    if (!worktree || !from) return;
    const timer = setTimeout(async () => (await possible) && workspace.prepareWorktree(project, from), 300);
    return () => clearTimeout(timer);
  });
  /** 名前を生成できるプラグイン */
  let namers = $state.raw<string[]>([]);
  $effect(() => {
    const asked = chosen;
    untrack(() => void branches.load(asked));
    const own = untrack(() => settings.config.projects?.[workspace.board.projects.find(({ id }) => id === asked)?.path ?? '']?.base);
    void (own ? Promise.resolve(own) : workspace.defaultBase(asked)).then((name) => {
      if (asked !== chosen) return;
      usual = name;
      // 待つ間に打ち始めていたら、そのままにする
      base ||= name;
    });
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
  /** 起点に選び直した、今あるブランチ。そのまま使うかも選べる。コミットを打ち込んだときは無い */
  const from = $derived(branches.all.find(({ name }) => name === base.trim() && name !== usual));
  const goingOn = $derived(!fresh && from !== undefined);
  const titleOf = (task: number | null) => workspace.board.tasks.find(({ id }) => id === task)?.title;
  /** 続きをするブランチで、もう作業しているタスク */
  const already = $derived(goingOn ? titleOf(from?.task ?? null) : undefined);

  function choose(id: number) {
    if (id === chosen) return;
    chosen = id;
    // ほかのプロジェクトのブランチは使えない
    [base, usual, folder, branch, fresh, namers, failure, picked] = ['', '', '', '', true, [], null, {}];
  }

  const run = () =>
    attempt(async () => {
      if (already !== undefined && from) return void (opening = from.task);
      // 調べ終わる前に押しても、作れるなら作る
      const place: Place = !worktree || !(await possible) ? { kind: 'project' } : goingOn ? { kind: 'existing', branch: base, folder } : { kind: 'new', branch, base, folder };
      const linking = link;
      opening = await workspace.addTask(chosen, draft.title, { place, launch: agent ? { command: starter, prompt: '', settings: Object.fromEntries(agent.options.map((option) => [option.key, valueOf(option)])) } : null });
      // タスクはできているので、紐付けだけの失敗では、作り直させない
      if (linking) await plugins.port.linkImport(opening, linking.plugin, linking.one).catch((e) => (workspace.error = toMessage(e)));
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
        <ComboField label={t('task-base')} icon="branch" bind:value={base} placeholder={t('task-base-example')} note={branches.state === 'fetching' ? t('task-base-fetching') : branches.state === 'stale' ? t('task-base-stale') : undefined} loading={branches.state === 'fetching'} onopen={() => void branches.refresh()} options={branches.all.map(({ name, folder, task }) => ({ value: name, detail: titleOf(task) ?? folder?.split('/').at(-1) }))} />
      {/if}
    {/await}
  </div>
  <div>
    <div class="title">
      <TextField label={t('task-title')} bind:value={workspace.draft.title} autofocus placeholder={t('task-title-example')} />
      {#each plugins.importers as one (one.plugin)}
        <button type="button" tabindex="0" aria-label={one.title} data-tooltip={one.title} onclick={() => (importing = one)}><ItemIcon icon={one.icon ? { image: one.icon } : 'plug'} /></button>
      {/each}
    </div>
    {#if link}
      <div class="link"><span>{t('task-import-linked', { title: `${link.one.label} ${link.one.title}`.trim() })}</span><IconButton icon="close" size={12} label={t('task-import-unlink')} onclick={() => (workspace.draft.link = null)} /></div>
    {/if}
  </div>
  <div class="row">
    {#await possible then can}
      {#if can}<SegmentField label={t('task-place')} bind:value={worktree} options={[{ value: true, label: t('task-place-worktree'), icon: 'tree' }, { value: false, label: t('task-place-project') }]} />{/if}
    {/await}
    <SelectField label={t('task-target')} bind:value={target} options={[{ value: '', label: t('task-target-here'), icon: 'monitor' }]} />
  </div>
  {#await possible then can}
    {#if can}
      {#if worktree}
        {#if from}
          <SelectField label={t('task-branch-use')} bind:value={fresh} options={[{ value: true, label: t('task-branch-new'), icon: 'plus' }, { value: false, label: t('task-branch-existing', { branch: from.name }), icon: 'branch' }]} />
        {/if}
        <div class="names">
          <div class="row">
            <TextField label={t('task-folder')} icon="tree" bind:value={folder} placeholder={t('task-folder-example')} disabled={generating} />
            {#if !goingOn}<TextField label={t('task-branch')} icon="branch" bind:value={branch} placeholder={t('task-branch-example')} disabled={generating} />{/if}
          </div>
          {#if namer}
            <div class="generate">
              <Button label={generating ? t('task-names-generating') : t('task-names-generate')} icon="sparkles" size="tiny" busy={generating} disabled={!draft.title.trim()} data-tooltip={t('task-names-by', { name: namer.name })} onclick={generate} />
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
</Dialog>
{#if importing}
  <ImportDialog
    project={chosen}
    plugin={importing.plugin}
    icon={importing.icon ? { image: importing.icon } : 'plug'}
    onPick={(one) => {
      workspace.draft = { title: one.title, link: { project: chosen, plugin: importing!.plugin, one } };
      importing = null;
    }}
    onClose={() => (importing = null)}
  />
{/if}

<style>
  .row {
    display: grid;
    grid-auto-columns: minmax(0, 1fr);
    grid-auto-flow: column;
    gap: var(--space-3);
  }

  .title {
    display: flex;
    gap: var(--space-2);
    align-items: flex-end;
  }

  .title > :global(div) {
    flex: 1;
  }

  /* 左の欄と、高さをそろえる */
  .title > button {
    display: grid;
    flex: none;
    place-items: center;
    padding: 6px var(--space-3);
    border: 1px solid var(--line);
    border-radius: var(--radius-m);
    background: var(--bg);
    font-size: var(--text-xl);
    line-height: 1.5;
  }

  .title > button::before {
    grid-area: 1 / 1;
    content: '\200b';
  }

  .title > button > :global(*) {
    grid-area: 1 / 1;
  }

  .title > button:hover {
    background: var(--raised);
  }

  .title > button:focus-visible {
    border-color: var(--focus);
    outline: none;
  }

  .link {
    display: flex;
    gap: var(--space-1);
    align-items: center;
    margin-block-start: var(--space-1);
    color: var(--muted);
    font-size: var(--text-s);
  }

  .link span {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .names {
    position: relative;
  }

  /* 右の欄の見出しと同じ行に置く */
  .generate {
    position: absolute;
    top: -2px;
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
