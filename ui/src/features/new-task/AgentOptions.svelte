<script lang="ts">
  import { getPlugins, getTranslate, getWorkspace } from '../../app/context.ts';
  import { toMessage } from '../../app/to-message.ts';
  import SelectField from '../../components/SelectField.svelte';
  import type { PluginChoice, PluginSetting } from '../../domain/plugin.ts';

  /** 始めるエージェントの設定のうち、選んで決めるもの（モデルなど）。chosen は、この 1 回だけ変えるもの（項目 → 値）。 */
  let { plugin, project, chosen = $bindable() }: { plugin: string; project: number | null; chosen: Record<string, string> } = $props();
  const t = getTranslate();
  const workspace = getWorkspace();
  const { port } = getPlugins();
  let settings = $state.raw<PluginSetting[]>([]);
  /** スクリプトが調べた選択肢（項目 → 選択肢）。調べ終わるまでと、調べられなければ、宣言に書いてあるもの */
  let asked = $state.raw<Record<string, PluginChoice[]>>({});

  $effect(() => {
    const [id, at] = [plugin, project];
    let current = true;
    asked = {};
    port.list(at).then(
      (all) => {
        if (!current) return;
        settings = all.find((one) => one.id === id)?.settings.filter(({ choices, asks }) => choices.length || asks) ?? [];
        for (const { key } of settings.filter(({ asks }) => asks)) {
          port.choices(id, key, at).then(
            (found) => current && (asked = { ...asked, [key]: found }),
            () => {},
          );
        }
      },
      (e) => void (workspace.error = toMessage(e)),
    );
    return () => (current = false);
  });

  const named = (value: string) => value || t('settings-none');
  function options({ key, choices, value, own }: PluginSetting) {
    const all = asked[key]?.map((one) => ({ value: one.value as string | null, label: one.title || named(one.value) })) ?? choices.map((one) => ({ value: one as string | null, label: named(one) }));
    const usual = String(own ?? value);
    return [{ value: null, label: t('task-option-usual', { value: all.find((one) => one.value === usual)?.label ?? named(usual) }) }, ...all];
  }
  function choose(key: string, value: string | null) {
    const { [key]: _, ...others } = chosen;
    chosen = value === null ? others : { ...others, [key]: value };
  }
</script>

<div>
  {#each settings as setting (setting.key)}
    <SelectField label={setting.title} bind:value={() => chosen[setting.key] ?? null, (value) => choose(setting.key, value)} options={options(setting)} />
  {/each}
</div>

<style>
  div {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: var(--space-3);
  }
</style>
