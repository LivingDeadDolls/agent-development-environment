<script lang="ts">
  import type { Snippet } from 'svelte';
  import { getPlugins, getSettings, getTranslate } from '../../app/context.ts';
  import Button from '../../components/Button.svelte';
  import Dialog from '../../components/Dialog.svelte';
  import SelectField from '../../components/SelectField.svelte';
  import type { AppearanceConfig, CustomTheme } from '../../domain/config.ts';
  import { themesFor } from '../../domain/theme.ts';
  import Row from './Row.svelte';
  import Section from './Section.svelte';
  import ThemeEditor from './ThemeEditor.svelte';
  import { turnPage } from './turn-page.ts';

  /** 「表示」の分類。children は、テーマのほかの項目。作ったテーマを編集する間は、全体がその画面に替わる。 */
  let { children }: { children: Snippet } = $props();
  const t = getTranslate();
  const settings = getSettings();
  const installed = getPlugins();
  const { appearance, themes } = $derived(settings.config);
  const setAppearance = (change: Partial<AppearanceConfig>) => settings.set('appearance', change);
  type Base = CustomTheme['base'];
  /** 選んだ配色を書く項目 */
  const chosen = { light: 'light_theme', dark: 'dark_theme' } as const;
  /** 標準のもの。id は空 */
  const standard = (base: Base) => ({ value: '', label: base === 'light' ? t('settings-theme-light') : t('settings-theme-dark') });
  const others = (base: Base) => themesFor(base, themes, installed.all).map(({ id, title }) => ({ value: id, label: title }));
  /** 選んであるもの。無くなっていれば、標準の色になっている */
  const current = (base: Base) => others(base).find(({ value }) => value === appearance[chosen[base]])?.value ?? '';
  /** 「テーマ」の選択肢の値。「システムに合わせる」のほかは、明るさと id */
  const fixed = (base: Base, id: string) => `${base}:${id}`;
  const fixedOptions = (base: Base, options: ReturnType<typeof others>) => options.map(({ value, label }) => ({ value: fixed(base, value), label }));
  function choose(value: string) {
    if (value === 'system') return setAppearance({ theme: value });
    const base = value.startsWith('light:') ? 'light' : 'dark';
    return setAppearance({ theme: base, [chosen[base]]: value.slice(base.length + 1) });
  }

  let top: HTMLElement;
  let editing = $state<string | null>(null);
  /** 削除を確かめているもの。消した後も、ダイアログが閉じるまで残す */
  let removing = $state.raw<{ id: string; title: string }>();
  let creating = $state(false);
  const show = (id: string | null) => void turnPage(top, () => (editing = id));

  /** 今見えているテーマを写して作り、それを選ぶ（色を変えると、すぐに見えるように） */
  async function create() {
    creating = true;
    const base: Base = matchMedia('(prefers-color-scheme: dark)').matches ? 'dark' : 'light';
    const colors = themesFor(base, themes, installed.all).find(({ id }) => id === appearance[chosen[base]])?.colors ?? {};
    let number = 1;
    while (themes[`custom-${number}`]) number++;
    const id = `custom-${number}`;
    await settings.set('themes', { [id]: { title: t('settings-theme-custom', { number }), base, colors } });
    // 保存できなかったときは、理由が画面の上に出ている
    if (themes[id]) {
      await setAppearance({ [chosen[base]]: id });
      show(id);
    }
    creating = false;
  }

  async function remove(id: string) {
    const item = chosen[themes[id].base];
    if (appearance[item] === id) await setAppearance({ [item]: '' });
    await settings.set('themes', { [id]: null });
    if (!themes[id]) show(null);
    return null;
  }
</script>

{#snippet when(label: string, base: Base)}
  <Row {label}><SelectField inline {label} bind:value={() => current(base), (id) => void setAppearance({ [chosen[base]]: id })} options={[standard(base), ...others(base)]} /></Row>
{/snippet}

<div bind:this={top}></div>
{#if editing !== null && themes[editing]}
  <ThemeEditor id={editing} onBack={() => show(null)} onRemove={() => (removing = { id: editing!, title: themes[editing!].title })} />
{:else}
  <Section>
    <Row label={t('settings-theme')}>
      <SelectField
        inline
        label={t('settings-theme')}
        bind:value={() => (appearance.theme === 'system' ? 'system' : fixed(appearance.theme, current(appearance.theme))), (value) => void choose(value)}
        options={[
          { value: 'system', label: t('settings-theme-system') },
          ...fixedOptions('light', [standard('light')]),
          ...fixedOptions('dark', [standard('dark')]),
          ...fixedOptions('light', others('light')),
          ...fixedOptions('dark', others('dark')),
        ]}
      />
    </Row>
    {#if appearance.theme === 'system'}
      {@render when(t('settings-theme-for-light'), 'light')}
      {@render when(t('settings-theme-for-dark'), 'dark')}
    {/if}
  </Section>
  <Section title={t('settings-section-themes')}>
    {#each Object.entries(themes) as [id, { title, base }] (id)}
      <Row label={title} detail={base === 'light' ? t('settings-theme-light') : t('settings-theme-dark')}>
        <Button label={t('settings-theme-edit')} aria-label={t('settings-theme-edit-name', { theme: title })} size="small" onclick={() => show(id)} />
      </Row>
    {/each}
    <Row label={t('settings-theme-create')} detail={t('settings-theme-create-detail')}>
      <Button label={t('settings-theme-create-submit')} size="small" disabled={creating} onclick={() => void create()} />
    </Row>
  </Section>
  {@render children()}
{/if}

{#if removing}
  <Dialog
    title={t('settings-theme-remove-title', { theme: removing.title })}
    submit={t('settings-theme-remove-submit')}
    cancel={t('dialog-cancel')}
    danger
    run={() => remove(removing!.id)}
    onClose={() => (removing = undefined)}
  >
    {t('settings-theme-remove-detail')}
  </Dialog>
{/if}
