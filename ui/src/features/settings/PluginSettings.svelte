<script lang="ts">
  import { getPlugins, getTranslate } from '../../app/context.ts';
  import IconButton from '../../components/IconButton.svelte';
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
  const { port, choices: asked } = getPlugins();
  const name = (key: string) => `${project}.${plugin.id}.${key}`;

  // 選べるものは、ほかの設定（モデルなど）でも変わるので、変わるたびに聞く。聞けなければ、宣言に書いてあるもののまま
  $effect(() => {
    let current = true;
    for (const { key } of settings.filter(({ asks }) => asks)) {
      const id = name(key);
      port.choices(plugin.id, key, project).then(
        (found) => current && (asked[id] = found),
        () => {},
      );
    }
    return () => (current = false);
  });
  const shown = (value: SettingValue) => (value === true ? t('settings-on') : value === false ? t('settings-off') : String(value) || t('settings-none'));
  /** プロジェクトの側で、全体の設定と同じにするときの表示 */
  const inherited = (value: string) => t('settings-inherit-value', { value });

  type Option = { value: SettingValue | null; label: string };
  function options({ key, choices, value, own }: Pick<PluginSetting, 'key' | 'choices' | 'value' | 'own'>): Option[] {
    const found = asked[name(key)]?.map((one) => ({ value: one.value, label: one.title || shown(one.value) }));
    const all: Option[] = found ?? (choices.length ? choices : [true, false]).map((one) => ({ value: one, label: shown(one) }));
    // 一覧から無くなった値でも、何を選んでいるかは見せる
    for (const now of [value, own]) if (now !== null && !all.some((one) => one.value === now)) all.push({ value: now, label: shown(now) });
    return project === null ? all : [{ value: null, label: inherited(all.find((one) => one.value === value)?.label ?? '') }, ...all];
  }

  const set = (key: string, value: SettingValue | null) => act(() => (value === null ? port.reset(plugin.id, key, project) : port.set(plugin.id, key, value, project)));
</script>

<Section {title}>
  {#each settings as setting (setting.key)}
    <Row label={setting.title} item="{plugin.id}.{setting.key}" detail={setting.detail}>{@render control(setting)}</Row>
  {/each}
</Section>

{#snippet control({ key, title: label, choices, value, own, secret }: PluginSetting)}
  {#if secret}
    <ValueField {label} type="password" value="" placeholder={value ? t('settings-secret-kept') : undefined} commit={(text) => set(key, text)} />
    {#if value}<IconButton icon="close" size={12} label={t('settings-secret-remove')} onclick={() => void set(key, null)} />{/if}
  {:else if choices.length || (project !== null && typeof value === 'boolean')}
    <SelectField inline {label} bind:value={() => (project === null ? value : own), (chosen) => void set(key, chosen)} options={options({ key, choices, value, own })} />
  {:else if typeof value === 'boolean'}
    <Switch {label} checked={value} onchange={(on) => void set(key, on)} />
  {:else}
    <ValueField
      {label}
      type={typeof value === 'number' ? 'number' : 'text'}
      value={String((project === null ? value : own) ?? '')}
      placeholder={project === null ? undefined : inherited(shown(value))}
      commit={(text) => set(key, text === '' ? null : text)}
    />
  {/if}
{/snippet}
