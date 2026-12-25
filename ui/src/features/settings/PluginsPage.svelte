<script lang="ts">
  import { getAttempt, getHost, getPlugins, getTranslate } from '../../app/context.ts';
  import Breadcrumbs from '../../components/Breadcrumbs.svelte';
  import Button from '../../components/Button.svelte';
  import CopyButton from '../../components/CopyButton.svelte';
  import Icon from '../../components/Icon.svelte';
  import { iconNamed } from '../../components/icons.ts';
  import Switch from '../../components/Switch.svelte';
  import type { Plugin } from '../../domain/plugin.ts';
  import PluginSettingPage from './PluginSettingPage.svelte';
  import PluginSettings from './PluginSettings.svelte';
  import PluginSummary from './PluginSummary.svelte';
  import Row from './Row.svelte';
  import Section from './Section.svelte';
  import { turnPage } from './turn-page.ts';

  /** プラグインの一覧と、選んだものの詳細。project があれば、そのプロジェクトで変えられる設定だけを出す。 */
  let { project }: { project: number | null } = $props();
  const t = getTranslate();
  const attempt = getAttempt();
  const plugins = getPlugins();
  const host = getHost();
  let shown = $state.raw<Plugin[]>([]);
  let error = $state<string | null>(null);
  /** 子ページの行を聞けなかった理由。裏で聞き直すので、操作の失敗とは分ける（成功しても、操作の失敗を消さない） */
  let unread = $state<string | null>(null);
  /** 詳細を開いているもの */
  let opened = $state<string | null>(null);
  const detailed = $derived(project === null ? shown.find(({ id }) => id === opened) : undefined);
  /** 「コマンド」のページ。プラグインが足すページの id には使えない文字にする */
  const COMMANDS = ':commands';
  /** 詳細の中で開いている子ページ */
  let turned = $state<string | null>(null);
  // 無効なもののスクリプトは動かせないので、子ページも出さない
  const subpages = $derived(detailed?.enabled && !detailed.problem ? detailed.setting_pages : []);
  const subpage = $derived(subpages.find(({ id }) => id === turned));
  const settings = $derived(detailed?.settings.filter(({ page }) => !page) ?? []);

  $effect(() => {
    // 変わったら（CLI から変えたときも）、対象のプロジェクトの値で読み直す
    void plugins.all;
    const asked = project;
    void act(async () => {
      const all = await plugins.port.list(asked);
      if (asked === project) shown = all;
    });
  });

  $effect(() => {
    // 子ページの操作で設定が変わると、読み直されて、ここも動く
    const id = detailed?.id;
    for (const page of subpages) if (id) void attempt(() => plugins.askRows(id, page.id)).then((problem) => (unread = problem));
  });

  let top: HTMLElement;
  /** 詳細か、一覧（null）を、先頭から見せる */
  const show = (id: string | null) => turnPage(top, () => ([opened, turned] = [id, null]));
  const turn = (page: string | null) => turnPage(top, () => (turned = page));
  /** 開いている子ページの名前 */
  const here = $derived(subpage?.title ?? (turned === COMMANDS && detailed?.commands.length ? t('settings-section-plugin-commands') : null));
  /** 今いる所までの道順 */
  const steps = $derived([
    { label: t('settings-page-plugins'), onclick: () => void show(null) },
    ...(detailed ? [{ label: detailed.name, onclick: here ? () => void turn(null) : undefined }] : []),
    ...(here ? [{ label: here }] : []),
  ]);
  const act = async (what: () => Promise<void>) => void (error = await attempt(what));
  const installed = $derived(shown.filter(({ builtin }) => !builtin));
  const bundled = $derived(shown.filter(({ builtin }) => builtin));
  /** プロジェクトごとに変えられる設定を持つ、有効なもの */
  const changeable = $derived(
    shown.filter(({ enabled }) => enabled).map((plugin) => ({ plugin, settings: plugin.settings.filter((setting) => setting.project) })).filter(({ settings }) => settings.length),
  );
</script>

{#snippet toggle({ id, name, enabled, problem, programs, commands, events, settings, themes, pages }: Plugin)}
  <!-- 配色だけのものは、有効にしなくても選べる -->
  {#if !themes.length || programs.length || commands.length || events.length || settings.length || pages.length}
    <Switch label={name} checked={enabled} disabled={!!problem && !enabled} onchange={(on) => void act(() => plugins.port.enable(id, on))} />
  {/if}
{/snippet}

{#snippet item(plugin: Plugin)}
  <div class="item">
    <!-- 行のどこを押しても開く。tabindex: 書かないと、WebKit は Tab でボタンに止まらない -->
    <button type="button" tabindex="0" onclick={() => void show(plugin.id)}><PluginSummary {plugin} /></button>
    {@render toggle(plugin)}
    <Icon name="chevron-right" size={14} />
  </div>
{/snippet}

{#snippet entry(id: string, title: string, icon: string | null = null, count = 0)}
  <Section>
    <div class="item">
      <button type="button" tabindex="0" onclick={() => void turn(id)}><b>{title}</b></button>
      {#if icon && count}<span role="img" aria-label={t('settings-plugin-page-count', { count })}><Icon name={iconNamed(icon, 'plug')} size={14} />{count}</span>{/if}
      <Icon name="chevron-right" size={14} />
    </div>
  </Section>
{/snippet}

<div bind:this={top}></div>
{#if error ?? unread}<p role="alert">{error ?? unread}</p>{/if}

{#if project !== null}
  {#each changeable as { plugin, settings } (plugin.id)}
    <PluginSettings title={plugin.name} {plugin} {settings} {project} {act} />
  {:else}
    <p class="none">{t('settings-plugins-none')}</p>
  {/each}
{:else if detailed && here}
  <Breadcrumbs label={t('settings-path')} {steps} />
  {#if subpage}
    <PluginSettingPage plugin={detailed} page={subpage} {act} />
  {:else}
    <Section>
      {#each detailed.commands as { id, title } (id)}
        {const command = $derived(t('settings-plugin-command', { plugin: detailed.id, command: id }))}
        <div class="command">
          <b>{title}</b>
          <div class="code">
            <pre><code>{command}</code></pre>
            <CopyButton label={t('settings-plugin-command-copy', { command })} copied={t('settings-plugin-command-copied')} onclick={() => host.copy(command)} />
          </div>
        </div>
      {/each}
    </Section>
  {/if}
{:else if detailed}
  <Breadcrumbs label={t('settings-path')} {steps} />
  <div class="head"><PluginSummary plugin={detailed} large />{@render toggle(detailed)}</div>
  {#if subpages.length || detailed.commands.length}
    <div class="pages">
      {#each subpages as { id, title, icon } (id)}{@render entry(id, title, icon, plugins.rowsOf(detailed.id, id)?.length)}{/each}
      {#if detailed.commands.length}{@render entry(COMMANDS, t('settings-section-plugin-commands'))}{/if}
    </div>
  {/if}
  {#if settings.length}
    <PluginSettings title={t('settings-section-plugin-settings')} plugin={detailed} {settings} {project} {act} />
  {/if}
  {#if detailed.themes.length}
    <Section title={t('settings-section-plugin-themes')}>
      {#each detailed.themes as { id, title, base } (id)}
        <Row label={title}><span>{base === 'light' ? t('settings-theme-light') : t('settings-theme-dark')}</span></Row>
      {/each}
    </Section>
  {/if}
  <Section>
    <Row label={t('settings-plugin-files')} detail={detailed.builtin ? t('settings-plugin-files-detail') : undefined}>
      <Button label={t('settings-plugin-folder')} size="small" onclick={() => void act(() => plugins.port.openFolder(detailed.id))} />
    </Row>
  </Section>
{:else}
  <Section title={t('settings-section-plugins')}>
    {#each installed as plugin (plugin.id)}{@render item(plugin)}{/each}
    <Row label={t('settings-plugin-add')} detail={t('settings-plugin-add-detail')}>
      <Button label={t('settings-plugin-folder')} size="small" onclick={() => void act(() => plugins.port.openFolder(null))} />
    </Row>
  </Section>
  {#if bundled.length}
    <Section title={t('settings-section-plugins-builtin')}>
      {#each bundled as plugin (plugin.id)}{@render item(plugin)}{/each}
    </Section>
  {/if}
{/if}

<style>
  p {
    margin: 0 0 var(--space-4);
    color: var(--err);
    font-size: var(--text-m);
    overflow-wrap: anywhere;
    user-select: text;
  }

  /* 下へ送っていても、失敗が見えるように */
  [role='alert'] {
    position: sticky;
    top: 0;
    z-index: 1;
    padding-block: var(--space-2);
    background: var(--panel);
  }

  p.none {
    color: var(--muted);
  }

  .item {
    position: relative;
    display: flex;
    gap: var(--space-3);
    align-items: center;
    padding: var(--space-3) var(--space-4);
    color: var(--muted);
  }

  .item:hover {
    background: color-mix(in srgb, var(--raised) 50%, transparent);
  }

  .item > button {
    display: flex;
    flex: 1;
    min-width: 0;
    color: var(--fg);
    text-align: start;
  }

  .item > button::after {
    position: absolute;
    inset: 0;
    content: '';
  }

  b {
    font-weight: 600;
  }

  /* 下の階層のページを開くもの。半分ずつの幅で並べ、1 つだけなら幅いっぱい */
  .pages {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    column-gap: var(--space-3);
  }

  .pages > :global(:only-child) {
    grid-column: 1 / -1;
  }

  .item > span {
    display: flex;
    flex: none;
    gap: var(--space-1);
    align-items: center;
    font-size: var(--text-m);
  }

  .command {
    padding: var(--space-3) var(--space-4);
  }

  .code {
    display: flex;
    align-items: center;
    margin-block-start: var(--space-2);
    padding-inline-end: var(--space-1);
    border: 1px solid var(--line);
    border-radius: var(--radius-m);
    background: var(--bg);
  }

  pre {
    flex: 1;
    overflow-x: auto;
    margin: 0;
    padding: var(--space-2) var(--space-3);
    font-family: ui-monospace, Menlo, monospace;
    font-size: var(--text-m);
    user-select: text;
  }

  code {
    font: inherit;
  }

  .item > button:focus-visible {
    outline: none;
  }

  .item > button:focus-visible::after {
    border-radius: var(--radius-l);
    outline: 2px solid var(--focus);
    outline-offset: -2px;
  }

  /* 行を押す範囲より前に出す */
  .item > :global([role='switch']) {
    position: relative;
    z-index: 1;
  }

  .head {
    display: flex;
    gap: var(--space-4);
    align-items: center;
    margin-block-end: var(--space-5);
  }
</style>
