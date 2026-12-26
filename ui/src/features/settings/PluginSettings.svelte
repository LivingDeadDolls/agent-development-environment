<script lang="ts">
  import { getPlugins, getTranslate } from '../../app/context.ts';
  import Icon from '../../components/Icon.svelte';
  import SelectField from '../../components/SelectField.svelte';
  import Switch from '../../components/Switch.svelte';
  import ValueField from '../../components/ValueField.svelte';
  import type { Plugin, PluginSetting, SettingGroup, SettingValue } from '../../domain/plugin.ts';
  import { chosenSet, type Chosen } from '../../domain/setting-group.ts';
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
    const found = asked[name(key)]?.map((one) => ({ value: one.value, label: one.label ?? (one.title || shown(one.value)) }));
    const all: Option[] = found ?? (choices.length ? choices : [true, false]).map((one) => ({ value: one, label: shown(one) }));
    // 一覧から無くなった値でも、何を選んでいるかは見せる
    for (const now of [value, own]) if (now !== null && !all.some((one) => one.value === now)) all.push({ value: now, label: shown(now) });
    return project === null ? all : [{ value: null, label: inherited(all.find((one) => one.value === value)?.label ?? '') }, ...all];
  }

  const set = (key: string, value: SettingValue | null) => act(() => (value === null ? port.reset(plugin.id, key, project) : port.set(plugin.id, key, value, project)));

  /** 折りたたみを、押して開いたか閉じたか。押すまでは、カスタムのときだけ開いておく */
  const unfolded = $state<Record<string, boolean>>({});
  /** 選んだばかりのセット。1 つずつ保存する間に、途中の組み合わせ（カスタム）を見せない */
  let picking = $state.raw<{ id: string; set: Chosen } | null>(null);
  const groupOf = (key: string) => plugin.setting_groups.find(({ keys }) => keys.includes(key));
  const partsOf = (group: SettingGroup) => settings.filter(({ key }) => group.keys.includes(key));
  const saved = (group: SettingGroup) => chosenSet(group, settings, project !== null);
  const chosen = (group: SettingGroup) => (picking?.id === group.id ? picking.set : saved(group));
  function setsOf(group: SettingGroup) {
    const sets: { value: Chosen; label: string; detail?: string }[] = group.sets.map((set, i) => ({ value: i, label: set.title, detail: set.detail }));
    const custom = { value: 'custom' as const, label: t('settings-plugin-group-custom') };
    const whole = chosenSet(group, settings, false);
    return [...(project === null ? [] : [{ value: null, label: inherited((typeof whole === 'number' ? group.sets[whole] : undefined)?.title ?? custom.label) }]), ...sets, ...(chosen(group) === 'custom' ? [custom] : [])];
  }
  async function pick(group: SettingGroup, set: Chosen) {
    if (set === 'custom') return;
    const mine = { id: group.id, set };
    picking = mine;
    const done = () => picking === mine && (picking = null);
    await act(async () => {
      try {
        for (const key of group.keys) await (set === null ? port.reset(plugin.id, key, project) : port.set(plugin.id, key, group.sets[set].values[key], project));
      } catch (e) {
        done();
        throw e;
      }
    });
    // ふつうは、保存したものが読み直されて届いたときに消える（下の $effect）。届かなくても、いつまでも残さない
    setTimeout(done, 5000);
  }
  $effect(() => {
    const group = plugin.setting_groups.find(({ id }) => id === picking?.id);
    if (group && saved(group) === picking?.set) picking = null;
  });
</script>

<Section {title}>
  {#each settings as setting (setting.key)}
    {const group = $derived(groupOf(setting.key))}
    {#if !group}
      {#if setting.code}
        <Row label={setting.title} item="{plugin.id}.{setting.key}" detail={setting.detail}>{#snippet wide()}{@render control(setting)}{/snippet}</Row>
      {:else}
        <Row label={setting.title} item="{plugin.id}.{setting.key}" detail={setting.detail}>{@render control(setting)}</Row>
      {/if}
    {:else if group.keys[0] === setting.key}
      {const open = $derived(unfolded[group.id] ?? chosen(group) === 'custom')}
      <Row label={group.title} item="{plugin.id}.{group.id}" detail={group.detail}>
        {#snippet below()}
          <!-- tabindex: 書かないと、WebKit は Tab でボタンに止まらない -->
          <button type="button" tabindex="0" aria-expanded={open} onclick={() => (unfolded[group.id] = !open)}><Icon name={open ? 'chevron-down' : 'chevron-right'} size={12} />{t('settings-plugin-group-parts')}</button>
        {/snippet}
        <SelectField inline label={group.title} bind:value={() => chosen(group), (set) => void pick(group, set)} options={setsOf(group)} />
      </Row>
      {#if open}
        <div class="parts">
          {#each partsOf(group) as part (part.key)}
            <Row label={part.title} item="{plugin.id}.{part.key}" detail={part.detail}>{@render control(part)}</Row>
          {/each}
        </div>
      {/if}
    {/if}
  {/each}
</Section>

{#snippet control({ key, title: label, choices, value, own, code }: PluginSetting)}
  {#if choices.length || (project !== null && typeof value === 'boolean')}
    <SelectField inline {label} bind:value={() => (project === null ? value : own), (chosen) => void set(key, chosen)} options={options({ key, choices, value, own })} />
  {:else if typeof value === 'boolean'}
    <Switch {label} checked={value} onchange={(on) => void set(key, on)} />
  {:else}
    <ValueField
      {code}
      {label}
      type={typeof value === 'number' ? 'number' : 'text'}
      value={String((project === null ? value : own) ?? '')}
      placeholder={project === null ? undefined : inherited(shown(value))}
      commit={(text) => set(key, text === '' ? null : text)}
    />
  {/if}
{/snippet}

<style>
  button {
    display: flex;
    gap: 2px;
    align-items: center;
    margin-block-start: 2px;
    margin-inline-start: -2px;
    border-radius: var(--radius-s);
    color: var(--muted);
    font-size: var(--text-m);
  }

  button:hover {
    color: var(--fg);
  }

  button:focus-visible {
    outline: 2px solid var(--focus);
    outline-offset: 2px;
  }

  .parts {
    padding-inline-start: var(--space-4);
    background: color-mix(in srgb, var(--bg) 60%, transparent);
  }

  /* 上の行に属するものなので、見出しを軽くする */
  .parts :global(b) {
    font-weight: normal;
  }
</style>
