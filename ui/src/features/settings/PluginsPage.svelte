<script lang="ts">
  import { getAttempt, getPlugins, getTranslate } from '../../app/context.ts';
  import Button from '../../components/Button.svelte';
  import Icon from '../../components/Icon.svelte';
  import Switch from '../../components/Switch.svelte';
  import type { Plugin } from '../../domain/plugin.ts';
  import PluginSettings from './PluginSettings.svelte';
  import PluginSummary from './PluginSummary.svelte';
  import Row from './Row.svelte';
  import Section from './Section.svelte';
  import { turnPage } from './turn-page.ts';

  /** プラグインの一覧と、選んだもの（opened）の詳細。project があれば、そのプロジェクトで変えられる設定だけを出す。 */
  let { project, opened = $bindable(null) }: { project: number | null; opened?: string | null } = $props();
  const t = getTranslate();
  const attempt = getAttempt();
  const plugins = getPlugins();
  let shown = $state.raw<Plugin[]>([]);
  let error = $state<string | null>(null);
  const detailed = $derived(project === null ? shown.find(({ id }) => id === opened) : undefined);

  $effect(() => {
    // 変わったら（CLI から変えたときも）、対象のプロジェクトの値で読み直す
    void plugins.all;
    const asked = project;
    void act(async () => {
      const all = await plugins.port.list(asked);
      if (asked === project) shown = all;
    });
  });

  let top: HTMLElement;
  /** 詳細か、一覧（null）を、先頭から見せる */
  const show = (id: string | null) => turnPage(top, () => (opened = id));
  const act = async (what: () => Promise<void>) => void (error = await attempt(what));
  const installed = $derived(shown.filter(({ builtin, parent }) => !builtin && !parent));
  const bundled = $derived(shown.filter(({ builtin, parent }) => builtin && !parent));
  /** 詳細を開いているプラグインが扱う、この Mac にあるエージェント */
  const agents = $derived(shown.filter(({ parent }) => parent !== null && parent === opened));
  /** プロジェクトごとに変えられる設定を持つ、有効なもの */
  const changeable = $derived(
    shown.filter(({ enabled }) => enabled).map((plugin) => ({ plugin, settings: plugin.settings.filter((setting) => setting.project) })).filter(({ settings }) => settings.length),
  );
</script>

{#snippet toggle({ id, name, enabled, problem, programs, commands, events, settings, themes, pages, sidebar }: Plugin)}
  <!-- 配色だけのものは、有効にしなくても選べる -->
  {#if !themes.length || programs.length || commands.length || events.length || settings.length || pages.length || sidebar}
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

<div bind:this={top}></div>
{#if error}<p role="alert">{error}</p>{/if}

{#if project !== null}
  {#each changeable as { plugin, settings } (plugin.id)}
    <PluginSettings title={plugin.name} {plugin} {settings} {project} {act} />
  {:else}
    <p class="none">{t('settings-plugins-none')}</p>
  {/each}
{:else if detailed}
  <div class="back"><Button label={t('settings-plugin-back')} icon="chevron-left" size="small" onclick={() => void show(detailed.parent)} /></div>
  <div class="head"><PluginSummary plugin={detailed} large />{@render toggle(detailed)}</div>
  {#if detailed.agents}
    <Section title={t('settings-section-plugin-agents')}>
      {#each agents as agent (agent.id)}{@render item(agent)}{/each}
      <Row label={t('settings-plugin-look')} detail={t('settings-plugin-look-detail')}>
        <Button label={t('settings-plugin-look-again')} size="small" onclick={() => void act(plugins.port.look)} />
      </Row>
    </Section>
  {/if}
  {#if detailed.settings.length}
    <PluginSettings title={t('settings-section-plugin-settings')} plugin={detailed} settings={detailed.settings} {project} {act} />
  {/if}
  {#if detailed.commands.length}
    <Section title={t('settings-section-plugin-commands')}>
      {#each detailed.commands as { id, title } (id)}
        <Row label={title} item="{detailed.id}.command.{id}"><kbd>{t('settings-plugin-command', { plugin: detailed.id, command: id })}</kbd></Row>
      {/each}
    </Section>
  {/if}
  {#if detailed.themes.length}
    <Section title={t('settings-section-plugin-themes')}>
      {#each detailed.themes as { id, title, base } (id)}
        <Row label={title} item="{detailed.id}.theme.{id}"><span>{base === 'light' ? t('settings-theme-light') : t('settings-theme-dark')}</span></Row>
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

  .back {
    display: flex;
    margin-block-end: var(--space-4);
  }

  .head {
    display: flex;
    gap: var(--space-4);
    align-items: center;
    margin-block-end: var(--space-5);
  }
</style>
