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
  import { choicesFor, CHOSEN, themeChange, themeChoices } from './theme-choices.ts';
  import { turnPage } from './turn-page.ts';

  /** 「表示」の分類。children は、テーマのほかの項目。作ったテーマを編集する間は、全体がその画面に替わる。 */
  let { children }: { children: Snippet } = $props();
  const t = getTranslate();
  const settings = getSettings();
  const installed = getPlugins();
  const { appearance, themes } = $derived(settings.config);
  const setAppearance = (change: Partial<AppearanceConfig>) => settings.set('appearance', change);
  type Base = CustomTheme['base'];
  const theme = $derived(themeChoices(t, settings.config, installed.all));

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
    const colors = themesFor(base, themes, installed.all).find(({ id }) => id === appearance[CHOSEN[base]])?.colors ?? {};
    let number = 1;
    while (themes[`custom-${number}`]) number++;
    const id = `custom-${number}`;
    await settings.set('themes', { [id]: { title: t('settings-theme-custom', { number }), base, colors } });
    // 保存できなかったときは、理由が画面の上に出ている
    if (themes[id]) {
      await setAppearance({ [CHOSEN[base]]: id });
      show(id);
    }
    creating = false;
  }

  async function remove(id: string) {
    const item = CHOSEN[themes[id].base];
    if (appearance[item] === id) await setAppearance({ [item]: '' });
    await settings.set('themes', { [id]: null });
    if (!themes[id]) show(null);
    return null;
  }
</script>

{#snippet when(label: string, base: Base)}
  {const options = $derived(choicesFor(t, base, themes, installed.all))}
  <!-- 選んでいた配色が無くなっていれば、標準の色になっている -->
  <Row {label}><SelectField inline {label} bind:value={() => options.find(({ value }) => value === appearance[CHOSEN[base]])?.value ?? '', (id) => void setAppearance({ [CHOSEN[base]]: id })} {options} /></Row>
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
        bind:value={() => theme.now, (value) => void setAppearance(themeChange(value))}
        options={theme.options}
      />
    </Row>
    {#if appearance.theme === 'system'}
      {@render when(t('settings-theme-for-light'), 'light')}
      {@render when(t('settings-theme-for-dark'), 'dark')}
    {/if}
  </Section>
  <Section title={t('settings-section-themes')}>
    {#each Object.entries(themes) as [id, { title, base }] (id)}
      <Row label={title} item="theme.{id}" detail={base === 'light' ? t('settings-theme-light') : t('settings-theme-dark')}>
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
