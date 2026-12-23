<script lang="ts">
  import { getFormat, getSettings, getTranslate } from '../../app/context.ts';
  import PagesDialog from '../../components/PagesDialog.svelte';
  import Switch from '../../components/Switch.svelte';
  import ValueField from '../../components/ValueField.svelte';
  import type { AppearanceConfig, TerminalConfig } from '../../domain/config.ts';
  import Row from './Row.svelte';
  import Section from './Section.svelte';

  /** 設定の画面。変えたものは、すぐに保存して反映する。 */
  let { page = 'appearance', onClose }: { page?: 'appearance' | 'terminal'; onClose: () => void } = $props();
  const t = getTranslate();
  const format = getFormat();
  const settings = getSettings();
  const { appearance, terminal } = $derived(settings.config);
  const setAppearance = (change: Partial<AppearanceConfig>) => settings.set('appearance', change);
  const setTerminal = (change: Partial<TerminalConfig>) => settings.set('terminal', change);
</script>

{#snippet toggle(label: string, checked: boolean, onchange: (on: boolean) => void, detail?: string)}
  <Row {label} {detail}><Switch {label} {checked} {onchange} /></Row>
{/snippet}

<PagesDialog
  title={t('settings-title')}
  label={t('settings-pages')}
  close={t('dialog-close')}
  pages={[
    { id: 'appearance', label: t('settings-page-appearance'), icon: 'eye' },
    { id: 'terminal', label: t('settings-page-terminal'), icon: 'terminal' },
  ]}
  bind:page
  {onClose}
>
  {#if settings.error}<p role="alert">{format(settings.error.key, settings.error.args)}</p>{/if}
  {#if page === 'appearance'}
    <Section>
      {@render toggle(t('settings-animation'), appearance.animation, (animation) => setAppearance({ animation }), t('settings-animation-detail'))}
      {@render toggle(t('settings-dim'), appearance.dim_unused, (dim_unused) => setAppearance({ dim_unused }), t('settings-dim-detail'))}
    </Section>
  {:else}
    <Section title={t('settings-section-text')}>
      <Row label={t('settings-font')} detail={t('settings-font-detail')}>
        <ValueField label={t('settings-font')} value={terminal.font} placeholder={t('settings-font-default')} commit={(font) => setTerminal({ font })} />
      </Row>
      <Row label={t('settings-font-size')}>
        <ValueField label={t('settings-font-size')} type="number" min="8" max="32" unit={t('settings-font-unit')} value={terminal.font_size} commit={(text) => setTerminal({ font_size: Math.round(Number(text)) || terminal.font_size })} />
      </Row>
    </Section>
    <Section title={t('settings-section-keys')}>
      {@render toggle(t('settings-shift-enter'), terminal.shift_enter_newline, (on) => setTerminal({ shift_enter_newline: on }), t('settings-shift-enter-detail'))}
      {@render toggle(t('settings-yen'), terminal.yen_as_backslash, (on) => setTerminal({ yen_as_backslash: on }), t('settings-yen-detail'))}
      {@render toggle(t('settings-option'), terminal.option_as_alt, (on) => setTerminal({ option_as_alt: on }), t('settings-option-detail'))}
    </Section>
    <Section title={t('settings-section-copy')}>
      {@render toggle(t('settings-copy-select'), terminal.copy_on_select, (on) => setTerminal({ copy_on_select: on }), t('settings-copy-select-detail'))}
      {@render toggle(t('settings-paste-right'), terminal.paste_on_right_click, (on) => setTerminal({ paste_on_right_click: on }))}
      {@render toggle(t('settings-paste-middle'), terminal.paste_on_middle_click, (on) => setTerminal({ paste_on_middle_click: on }))}
      {@render toggle(t('settings-trim'), terminal.trim_indent_on_copy, (on) => setTerminal({ trim_indent_on_copy: on }), t('settings-trim-detail'))}
      {@render toggle(t('settings-program-copy'), terminal.program_can_copy, (on) => setTerminal({ program_can_copy: on }), t('settings-program-copy-detail'))}
    </Section>
  {/if}
</PagesDialog>

<style>
  p {
    margin: 0 0 var(--space-4);
    color: var(--err);
    font-size: var(--text-m);
    overflow-wrap: anywhere;
    user-select: text;
  }
</style>
