<script lang="ts">
  import { getSettings, getTranslate } from '../../app/context.ts';
  import Button from '../../components/Button.svelte';
  import ColorField from '../../components/ColorField.svelte';
  import ValueField from '../../components/ValueField.svelte';
  import type { CustomTheme } from '../../domain/config.ts';
  import { written } from '../../domain/theme.ts';
  import Row from './Row.svelte';
  import Section from './Section.svelte';
  import { standardColors } from './standard-colors.ts';

  /** 利用者が作った配色の編集。変えたものは、すぐに保存する。その配色を選んでいれば、画面の色もすぐに変わる。 */
  let { id, onBack, onRemove }: { id: string; onBack: () => void; onRemove: () => void } = $props();
  const t = getTranslate();
  const settings = getSettings();
  /** 保存を待っているもの */
  let draft = $state.raw<CustomTheme | null>(null);
  const theme = $derived(draft ?? settings.config.themes[id]);
  const base = $derived(theme.base);
  let standard = $state.raw<Record<string, string>>({});
  $effect(() => void (standard = standardColors(base)));
  const colors = $derived<Record<string, string>>({ ...standard, ...written(theme.colors) });

  /** 色を引きずって選ぶ間は、続けて呼ばれる。保存を待つ間に変えたものは、最後の 1 つだけを保存する */
  async function change(part: Partial<CustomTheme>) {
    const saving = draft !== null;
    draft = { ...theme, ...part };
    if (saving) return;
    for (let saved: CustomTheme | null = null; saved !== draft; ) {
      saved = draft;
      await settings.set('themes', { [id]: saved });
    }
    draft = null;
  }
  async function rename(text: string) {
    const title = text.trim();
    if (title) await change({ title });
  }

  // 名前は crates/kernel/src/theme.rs の COLORS
  const screen = [
    ['background', t('settings-color-background')],
    ['panel', t('settings-color-panel')],
    ['raised', t('settings-color-raised')],
    ['text', t('settings-color-text')],
    ['muted', t('settings-color-muted')],
    ['line', t('settings-color-line')],
    ['accent', t('settings-color-accent')],
    ['on_accent', t('settings-color-on-accent')],
    ['focus', t('settings-color-focus')],
    ['blocked', t('settings-color-blocked')],
    ['done', t('settings-color-done')],
    ['error', t('settings-color-error')],
    ['match', t('settings-color-match')],
    ['match_current', t('settings-color-match-current')],
  ];
  const terminal = [
    ['black', t('settings-color-black')],
    ['red', t('settings-color-red')],
    ['green', t('settings-color-green')],
    ['yellow', t('settings-color-yellow')],
    ['blue', t('settings-color-blue')],
    ['magenta', t('settings-color-magenta')],
    ['cyan', t('settings-color-cyan')],
    ['white', t('settings-color-white')],
    ['bright_black', t('settings-color-bright-black')],
    ['bright_red', t('settings-color-bright-red')],
    ['bright_green', t('settings-color-bright-green')],
    ['bright_yellow', t('settings-color-bright-yellow')],
    ['bright_blue', t('settings-color-bright-blue')],
    ['bright_magenta', t('settings-color-bright-magenta')],
    ['bright_cyan', t('settings-color-bright-cyan')],
    ['bright_white', t('settings-color-bright-white')],
  ];
</script>

{#snippet fields(title: string, names: string[][])}
  <Section {title}>
    {#each names as [name, label] (name)}
      <Row {label}><ColorField {label} value={colors[name]} onchange={(color) => change({ colors: { ...theme.colors, [name]: color } })} /></Row>
    {/each}
  </Section>
{/snippet}

<div class="back"><Button label={t('settings-theme-back')} icon="chevron-left" size="small" onclick={onBack} /></div>
<Section>
  <Row label={t('settings-theme-name')}><ValueField label={t('settings-theme-name')} value={theme.title} commit={rename} /></Row>
</Section>
{@render fields(t('settings-section-colors-app'), screen)}
{@render fields(t('settings-section-colors-terminal'), terminal)}
<Section>
  <Row label={t('settings-theme-remove')}><Button label={t('settings-theme-remove-submit')} size="small" danger onclick={onRemove} /></Row>
</Section>

<style>
  .back {
    display: flex;
    margin-block-end: var(--space-4);
  }
</style>
