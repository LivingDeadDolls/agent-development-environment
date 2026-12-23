<script lang="ts">
  import { getAttempt, getPlugins, getTranslate } from '../../app/context.ts';
  import Button from '../../components/Button.svelte';
  import SelectField from '../../components/SelectField.svelte';
  import Switch from '../../components/Switch.svelte';
  import ValueField from '../../components/ValueField.svelte';
  import type { Plugin, SettingValue } from '../../domain/plugin.ts';
  import Row from './Row.svelte';
  import Section from './Section.svelte';

  /** プラグインのオンとオフと、宣言された設定。project は、設定の対象（null なら、すべてのプロジェクト）。 */
  let { project }: { project: number | null } = $props();
  const t = getTranslate();
  const attempt = getAttempt();
  const plugins = getPlugins();
  let shown = $state.raw<Plugin[]>([]);
  let error = $state<string | null>(null);

  $effect(() => {
    // 変わったら（CLI から変えたときも）、対象のプロジェクトの値で読み直す
    void plugins.all;
    const asked = project;
    void plugins.port.list(asked).then((all) => {
      if (asked === project) shown = all;
    });
  });

  const act = async (what: () => Promise<void>) => void (error = await attempt(what));
  const set = (plugin: Plugin, key: string, value: SettingValue | null) =>
    act(() => (value === null ? plugins.port.reset(plugin.id, key, project) : plugins.port.set(plugin.id, key, value, project)));
  /** 対象で変えられる設定を持つ、オンのもの */
  const changeable = $derived(
    shown.filter(({ enabled }) => enabled).map((plugin) => ({ plugin, settings: plugin.settings.filter((setting) => project === null || setting.project) })).filter(({ settings }) => settings.length),
  );
  const onOff = (on: SettingValue) => (on === true ? t('settings-on') : on === false ? t('settings-off') : String(on));
  /** プロジェクトの側で、全体の設定と同じにする選択肢 */
  const inherit = (value: SettingValue) => ({ value: null, label: t('settings-inherit-value', { value: onOff(value) || t('settings-none') }) });
</script>

{#if error}<p role="alert">{error}</p>{/if}

{#if project === null}
  <Section title={t('settings-section-plugins')}>
    {#each shown as { id, name, detail, enabled, problem } (id)}
      <Row label={name} detail={problem ? t('settings-plugin-problem', { problem }) : detail}>
        <Switch label={name} checked={enabled} disabled={!!problem && !enabled} onchange={(on) => void act(() => plugins.port.enable(id, on))} />
      </Row>
    {/each}
    <Row label={t('settings-plugin-add')} detail={t('settings-plugin-add-detail')}>
      <Button label={t('settings-plugin-folder')} size="small" onclick={() => void act(plugins.port.openFolder)} />
    </Row>
  </Section>
{/if}

{#each changeable as { plugin, settings } (plugin.id)}
  <Section title={plugin.name}>
    {#each settings as { key, title: label, detail, choices, value, own, project: perProject } (key)}
      <Row {label} {detail} tag={project === null && perProject ? t('settings-per-project') : undefined}>
        {#if choices.length || (project !== null && typeof value === 'boolean')}
          <SelectField
            inline
            {label}
            bind:value={() => (project === null ? value : own), (chosen) => void set(plugin, key, chosen)}
            options={[...(project === null ? [] : [inherit(value)]), ...(choices.length ? choices : [true, false]).map((one) => ({ value: one, label: onOff(one) || t('settings-none') }))]}
          />
        {:else if typeof value === 'boolean'}
          <Switch {label} checked={value} onchange={(on) => void set(plugin, key, on)} />
        {:else}
          <ValueField
            {label}
            type={typeof value === 'number' ? 'number' : 'text'}
            value={String((project === null ? value : own) ?? '')}
            placeholder={project === null ? undefined : inherit(value).label}
            commit={(text) => set(plugin, key, text === '' ? null : text)}
          />
        {/if}
      </Row>
    {/each}
  </Section>
{:else}
  {#if project !== null}<p class="none">{t('settings-plugins-none')}</p>{/if}
{/each}

<style>
  p {
    margin: 0 0 var(--space-4);
    color: var(--err);
    font-size: var(--text-m);
    overflow-wrap: anywhere;
    user-select: text;
  }

  p.none {
    color: var(--muted);
  }
</style>
