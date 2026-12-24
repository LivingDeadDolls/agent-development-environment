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

  /** 「表示」の分類。テーマと配色。children は、ほかの項目。作った配色を編集する間は、全体がその画面に替わる。 */
  let { children }: { children: Snippet } = $props();
  const t = getTranslate();
  const settings = getSettings();
  const installed = getPlugins();
  const { appearance, themes } = $derived(settings.config);
  const setAppearance = (change: Partial<AppearanceConfig>) => settings.set('appearance', change);
  /** 選んだ配色を書く項目 */
  const chosen = { light: 'light_theme', dark: 'dark_theme' } as const;

  let top: HTMLElement;
  let editing = $state<string | null>(null);
  /** 削除を確かめているもの。消した後も、ダイアログが閉じるまで残す */
  let removing = $state.raw<{ id: string; title: string }>();
  let creating = $state(false);
  const show = (id: string | null) => void turnPage(top, () => (editing = id));

  /** 今見えている配色を写して作り、それを選ぶ（色を変えると、すぐに見えるように） */
  async function create() {
    creating = true;
    const base: CustomTheme['base'] = matchMedia('(prefers-color-scheme: dark)').matches ? 'dark' : 'light';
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

{#snippet colors(label: string, base: CustomTheme['base'], all: ReturnType<typeof themesFor>)}
  <Row {label}>
    <!-- 選んだ配色が無くなっていれば、標準の色になっている -->
    <SelectField
      inline
      {label}
      bind:value={() => (all.some(({ id }) => id === appearance[chosen[base]]) ? appearance[chosen[base]] : ''), (id) => void setAppearance({ [chosen[base]]: id })}
      options={[{ value: '', label: t('settings-theme-standard') }, ...all.map(({ id, title }) => ({ value: id, label: title }))]}
    />
  </Row>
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
        bind:value={() => appearance.theme, (theme) => void setAppearance({ theme })}
        options={[
          { value: 'system', label: t('settings-theme-system') },
          { value: 'light', label: t('settings-theme-light') },
          { value: 'dark', label: t('settings-theme-dark') },
        ]}
      />
    </Row>
    {#if appearance.theme !== 'dark'}{@render colors(t('settings-theme-for-light'), 'light', themesFor('light', themes, installed.all))}{/if}
    {#if appearance.theme !== 'light'}{@render colors(t('settings-theme-for-dark'), 'dark', themesFor('dark', themes, installed.all))}{/if}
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
