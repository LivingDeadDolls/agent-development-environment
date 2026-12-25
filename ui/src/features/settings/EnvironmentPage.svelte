<script lang="ts">
  import { onMount } from 'svelte';
  import { getAttempt, getSettings, getTranslate } from '../../app/context.ts';
  import Button from '../../components/Button.svelte';
  import IconButton from '../../components/IconButton.svelte';
  import SelectField from '../../components/SelectField.svelte';
  import TextAreaField from '../../components/TextAreaField.svelte';
  import ValueField from '../../components/ValueField.svelte';
  import type { Variable } from '../../domain/config.ts';
  import type { Project } from '../../domain/workspace.ts';
  import Row from './Row.svelte';
  import Section from './Section.svelte';

  /** プロジェクトの環境変数。値は、そのままの文字か、値を出すコマンド（鍵を、設定ファイルに書かずに済むように）。 */
  let { project }: { project: Project } = $props();
  const t = getTranslate();
  const attempt = getAttempt();
  const { environment } = getSettings();

  let all = $state.raw<Variable[]>([]);
  let error = $state<string | null>(null);
  /** 値を確かめた結果（名前 → 取り出せたか）。変えたら消える */
  let checked = $state.raw<Record<string, boolean>>({});
  let pasted = $state('');

  async function act(what: () => Promise<unknown>): Promise<boolean> {
    error = await attempt(what);
    all = await environment.list(project.id).catch(() => all);
    return error === null;
  }
  onMount(() => void act(async () => {}));

  const set = async (one: Variable) => {
    checked = {};
    await act(() => environment.set(project.id, one));
  };
  async function check(one: Variable) {
    const done = await act(() => environment.check(project.id, one.name));
    checked = { ...checked, [one.name]: done };
  }
  async function add(name: string) {
    if (!name.trim()) return;
    // 空の値で、今の値を消してしまわないように
    if (all.some((one) => one.name === name.trim())) error = t('settings-env-exists', { name: name.trim() });
    else await act(() => environment.set(project.id, { name, value: '', run: false }));
  }
  async function take() {
    if (await act(() => environment.take(project.id, pasted))) pasted = '';
  }
</script>

{#if error}<p role="alert">{error}</p>{/if}
<Section>
  {#each all as one (one.name)}
    <Row label={one.name} item="env.{one.name}" detail={checked[one.name] ? t('settings-env-checked') : undefined}>
      <div>
        <SelectField inline label={t('settings-env-kind', { name: one.name })} bind:value={() => one.run, (run) => void set({ ...one, run })} options={[{ value: false, label: t('settings-env-text') }, { value: true, label: t('settings-env-run') }]} />
        <ValueField label={t('settings-env-value', { name: one.name })} value={one.value} placeholder={one.run ? t('settings-env-run-example') : undefined} commit={(value) => set({ ...one, value })} />
        {#if one.run}<Button size="small" label={t('settings-env-check')} onclick={() => void check(one)} />{/if}
        <IconButton icon="close" size={12} label={t('settings-env-remove', { name: one.name })} onclick={() => void act(() => environment.remove(project.id, one.name))} />
      </div>
    </Row>
  {/each}
  <Row label={t('settings-env-add')} detail={t('settings-env-detail')}>
    <ValueField label={t('settings-env-name')} value="" placeholder={t('settings-env-name-example')} commit={add} />
  </Row>
</Section>
<div class="paste">
  <TextAreaField label={t('settings-env-paste')} bind:value={pasted} placeholder={t('settings-env-paste-example')} />
  <div><Button size="small" label={t('settings-env-take')} disabled={!pasted.trim()} onclick={() => void take()} /></div>
</div>

<style>
  div {
    display: flex;
    gap: var(--space-2);
    align-items: center;
  }

  .paste {
    flex-direction: column;
    align-items: stretch;
  }

  p {
    margin: 0 0 var(--space-4);
    color: var(--err);
    font-size: var(--text-m);
    overflow-wrap: anywhere;
    user-select: text;
  }
</style>
