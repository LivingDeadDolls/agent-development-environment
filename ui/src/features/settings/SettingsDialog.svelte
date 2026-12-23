<script lang="ts">
  import { getFormat, getHost, getSettings, getTranslate } from '../../app/context.ts';
  import Button from '../../components/Button.svelte';
  import PagesDialog from '../../components/PagesDialog.svelte';
  import SelectField from '../../components/SelectField.svelte';
  import Switch from '../../components/Switch.svelte';
  import ValueField from '../../components/ValueField.svelte';
  import type { AppearanceConfig, GeneralConfig, TerminalConfig } from '../../domain/config.ts';
  import Row from './Row.svelte';
  import Section from './Section.svelte';

  /** 設定の画面。変えたものは、すぐに保存して反映する。 */
  let { page = 'general', onClose }: { page?: 'general' | 'appearance' | 'terminal'; onClose: () => void } = $props();
  const t = getTranslate();
  const format = getFormat();
  const settings = getSettings();
  const version = getHost().version();
  const { general, appearance, terminal } = $derived(settings.config);
  const setGeneral = (change: Partial<GeneralConfig>) => settings.set('general', change);
  const setAppearance = (change: Partial<AppearanceConfig>) => settings.set('appearance', change);
  const setTerminal = (change: Partial<TerminalConfig>) => settings.set('terminal', change);
</script>

{#snippet number(label: string, value: number, unit: string, min: number, max: number, commit: (value: number) => Promise<void>, detail?: string, step = 1)}
  <Row {label} {detail}>
    <!-- 空欄は 0 ではなく、元の値に戻す -->
    <ValueField {label} type="number" {min} {max} {step} {unit} {value} commit={(text) => commit(text ? (step < 1 ? Number(text) : Math.round(Number(text))) : value)} />
  </Row>
{/snippet}

{#snippet toggle(label: string, checked: boolean, onchange: (on: boolean) => void, detail?: string)}
  <Row {label} {detail}><Switch {label} {checked} {onchange} /></Row>
{/snippet}

<PagesDialog
  title={t('settings-title')}
  label={t('settings-pages')}
  close={t('dialog-close')}
  pages={[
    { id: 'general', label: t('settings-page-general'), icon: 'sliders' },
    { id: 'appearance', label: t('settings-page-appearance'), icon: 'eye' },
    { id: 'terminal', label: t('settings-page-terminal'), icon: 'terminal' },
  ]}
  bind:page
  {onClose}
>
  {#if settings.error}<p role="alert">{format(settings.error.key, settings.error.args)}</p>{/if}
  {#if page === 'general'}
    <!-- 2 つ目の言語ができたら、選んだものを設定に保存する -->
    <Section title={t('settings-section-language')}>
      <Row label={t('settings-language')} detail={t('settings-language-detail')}>
        <SelectField inline label={t('settings-language')} value="ja" options={[{ value: 'ja', label: t('settings-language-ja') }]} />
      </Row>
    </Section>
    <Section title={t('settings-section-confirm')}>
      {@render toggle(t('settings-confirm-close'), general.confirm_close, (confirm_close) => setGeneral({ confirm_close }), t('settings-confirm-close-detail'))}
    </Section>
    <Section title={t('settings-section-file')}>
      <Row label={t('settings-file')} detail={t('settings-file-detail')}><Button label={t('settings-file-open')} size="small" onclick={settings.open} /></Row>
    </Section>
    <!-- 配布先と署名が決まるまで、見た目だけ。確かめには行かない -->
    <Section title={t('settings-section-update')}>
      <Row label={t('settings-version')} detail={t('settings-update-detail')}>
        <span>{#await version then version}{version}{/await}</span>
        <Button label={t('settings-update-check')} size="small" disabled />
      </Row>
      <Row label={t('settings-update-auto')} detail={t('settings-update-auto-detail')}><Switch label={t('settings-update-auto')} checked={false} disabled /></Row>
    </Section>
  {:else if page === 'appearance'}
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
      {@render number(t('settings-zoom'), appearance.zoom, t('settings-unit-percent'), 50, 200, (zoom) => setAppearance({ zoom }), t('settings-zoom-detail'), 10)}
      {@render toggle(t('settings-animation'), appearance.animation, (animation) => setAppearance({ animation }), t('settings-animation-detail'))}
      {@render toggle(t('settings-dim'), appearance.dim_unused, (dim_unused) => setAppearance({ dim_unused }), t('settings-dim-detail'))}
    </Section>
  {:else}
    <Section title={t('settings-section-start')}>
      <Row label={t('settings-shell')} detail={t('settings-shell-detail')}>
        <ValueField label={t('settings-shell')} value={terminal.shell} placeholder={t('settings-shell-default')} commit={(shell) => setTerminal({ shell })} />
      </Row>
    </Section>
    <Section title={t('settings-section-text')}>
      <Row label={t('settings-font')} detail={t('settings-font-detail')}>
        <ValueField label={t('settings-font')} value={terminal.font} placeholder={t('settings-font-default')} commit={(font) => setTerminal({ font })} />
      </Row>
      {@render number(t('settings-font-size'), terminal.font_size, t('settings-unit-px'), 8, 32, (font_size) => setTerminal({ font_size }))}
      {@render number(t('settings-line-height'), terminal.line_height, t('settings-unit-times'), 1, 2, (line_height) => setTerminal({ line_height }), undefined, 0.1)}
      {@render number(t('settings-padding'), terminal.padding, t('settings-unit-px'), 0, 40, (padding) => setTerminal({ padding }), t('settings-padding-detail'))}
      <Row label={t('settings-cursor')}>
        <SelectField
          inline
          label={t('settings-cursor')}
          bind:value={() => terminal.cursor, (cursor) => void setTerminal({ cursor })}
          options={[
            { value: 'block', label: t('settings-cursor-block') },
            { value: 'bar', label: t('settings-cursor-bar') },
            { value: 'underline', label: t('settings-cursor-underline') },
          ]}
        />
      </Row>
      {@render toggle(t('settings-cursor-blink'), terminal.cursor_blink, (cursor_blink) => setTerminal({ cursor_blink }))}
      {@render number(t('settings-scrollback'), terminal.scrollback, t('settings-unit-lines'), 0, 100000, (scrollback) => setTerminal({ scrollback }), t('settings-scrollback-detail'), 1000)}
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
  span {
    margin-inline-end: var(--space-3);
    color: var(--muted);
    font-size: var(--text-m);
  }

  p {
    margin: 0 0 var(--space-4);
    color: var(--err);
    font-size: var(--text-m);
    overflow-wrap: anywhere;
    user-select: text;
  }
</style>
