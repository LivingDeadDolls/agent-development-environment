<script lang="ts">
  import { getPlugins, getTranslate } from '../../app/context.ts';
  import SelectField from '../../components/SelectField.svelte';
  import Switch from '../../components/Switch.svelte';
  import ValueField from '../../components/ValueField.svelte';
  import type { Plugin, PluginSetting, SettingValue } from '../../domain/plugin.ts';
  import Row from './Row.svelte';
  import Section from './Section.svelte';

  /** プラグインが宣言した設定。project は、設定の対象（null なら、すべてのプロジェクト）。 */
  interface Props {
    title: string;
    plugin: Plugin;
    settings: PluginSetting[];
    project: number | null;
    act: (what: () => Promise<void>) => Promise<void>;
  }
  let { title, plugin, settings, project, act }: Props = $props();
  const t = getTranslate();
  const { port } = getPlugins();

  const set = (key: string, value: SettingValue | null) => act(() => (value === null ? port.reset(plugin.id, key, project) : port.set(plugin.id, key, value, project)));
  const shown = (value: SettingValue) => (value === true ? t('settings-on') : value === false ? t('settings-off') : String(value) || t('settings-none'));
  /** プロジェクトの側で、全体の設定と同じにする選択肢 */
  const inherit = (value: SettingValue) => ({ value: null, label: t('settings-inherit-value', { value: shown(value) }) });
</script>

<Section {title}>
  {#each settings as { key, title: label, detail, choices, value, own, project: perProject } (key)}
    <Row {label} {detail} tag={project === null && perProject ? t('settings-per-project') : undefined}>
      {#if choices.length || (project !== null && typeof value === 'boolean')}
        <SelectField
          inline
          {label}
          bind:value={() => (project === null ? value : own), (chosen) => void set(key, chosen)}
          options={[...(project === null ? [] : [inherit(value)]), ...(choices.length ? choices : [true, false]).map((one) => ({ value: one, label: shown(one) }))]}
        />
      {:else if typeof value === 'boolean'}
        <Switch {label} checked={value} onchange={(on) => void set(key, on)} />
      {:else}
        <ValueField
          {label}
          type={typeof value === 'number' ? 'number' : 'text'}
          value={String((project === null ? value : own) ?? '')}
          placeholder={project === null ? undefined : inherit(value).label}
          commit={(text) => set(key, text === '' ? null : text)}
        />
      {/if}
    </Row>
  {/each}
</Section>
