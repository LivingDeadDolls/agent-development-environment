<script lang="ts">
  import { getHost, getSettings, getTranslate } from '../../app/context.ts';
  import Button from '../../components/Button.svelte';
  import SelectField from '../../components/SelectField.svelte';
  import Switch from '../../components/Switch.svelte';
  import ValueField from '../../components/ValueField.svelte';
  import type { TerminalConfig } from '../../domain/config.ts';
  import { joinArguments, splitArguments } from '../../domain/arguments.ts';
  import ImportRow from './ImportRow.svelte';
  import Row from './Row.svelte';
  import Section from './Section.svelte';

  /** 設定の「ターミナル」。 */
  const t = getTranslate();
  const settings = getSettings();
  const host = getHost();
  const { terminal } = $derived(settings.config);
  const set = (change: Partial<TerminalConfig>) => settings.set('terminal', change);
  const weights = [300, 400, 500, 600, 700, 800].map((value) => ({ value, label: String(value) }));
  /** 選べる濃さ。設定ファイルに書けば、1〜21 のどれにもできる */
  const contrasts = $derived([...new Set([0, 1, 3, 4.5, 7, terminal.contrast])].toSorted((a, b) => a - b));
  const contrastLabel = (value: number) => (value === 0 ? t('settings-contrast-auto') : value === 1 ? t('settings-off') : t('settings-contrast-ratio', { ratio: String(value) }));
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

<Section title={t('settings-section-start')}>
  <Row label={t('settings-shell')} detail={t('settings-shell-detail')}>
    <ValueField label={t('settings-shell')} value={terminal.shell} placeholder={t('settings-shell-default')} commit={(shell) => set({ shell })} />
  </Row>
  <Row label={t('settings-shell-args')} detail={t('settings-shell-args-detail')}>
    <ValueField label={t('settings-shell-args')} value={joinArguments(terminal.shell_args)} placeholder={t('settings-shell-args-example')} commit={(text) => set({ shell_args: splitArguments(text) })} />
  </Row>
  {@render toggle(t('settings-restore'), terminal.restore_screen, (restore_screen) => set({ restore_screen }), t('settings-restore-detail'))}
  <Row label={t('settings-access')} detail={t('settings-access-detail')}><Button label={t('settings-notice-allow-open')} size="small" onclick={host.openAccessSettings} /></Row>
  <ImportRow />
</Section>
<Section title={t('settings-section-text')}>
  <Row label={t('settings-font')} detail={t('settings-font-detail')}>
    <ValueField label={t('settings-font')} value={terminal.font} placeholder={t('settings-font-default')} commit={(font) => set({ font })} />
  </Row>
  {@render number(t('settings-font-size'), terminal.font_size, t('settings-unit-px'), 8, 32, (font_size) => set({ font_size }))}
  <Row label={t('settings-font-weight')}>
    <SelectField inline label={t('settings-font-weight')} bind:value={() => terminal.font_weight, (font_weight) => void set({ font_weight })} options={weights} />
  </Row>
  <Row label={t('settings-bold-weight')}>
    <SelectField inline label={t('settings-bold-weight')} bind:value={() => terminal.bold_weight, (bold_weight) => void set({ bold_weight })} options={weights} />
  </Row>
  {@render toggle(t('settings-ligatures'), terminal.ligatures, (ligatures) => set({ ligatures }), t('settings-ligatures-detail'))}
  {@render number(t('settings-line-height'), terminal.line_height, t('settings-unit-times'), 1, 2, (line_height) => set({ line_height }), undefined, 0.1)}
  {@render number(t('settings-padding'), terminal.padding, t('settings-unit-px'), 0, 40, (padding) => set({ padding }), t('settings-padding-detail'))}
</Section>
<Section title={t('settings-section-screen')}>
  <Row label={t('settings-contrast')} detail={t('settings-contrast-detail')}>
    <SelectField inline label={t('settings-contrast')} bind:value={() => terminal.contrast, (contrast) => void set({ contrast })} options={contrasts.map((value) => ({ value, label: contrastLabel(value) }))} />
  </Row>
  {@render toggle(t('settings-bright-bold'), terminal.bright_bold, (bright_bold) => set({ bright_bold }))}
  <Row label={t('settings-cursor')}>
    <SelectField
      inline
      label={t('settings-cursor')}
      bind:value={() => terminal.cursor, (cursor) => void set({ cursor })}
      options={[
        { value: 'block', label: t('settings-cursor-block') },
        { value: 'bar', label: t('settings-cursor-bar') },
        { value: 'underline', label: t('settings-cursor-underline') },
      ]}
    />
  </Row>
  {@render toggle(t('settings-cursor-blink'), terminal.cursor_blink, (cursor_blink) => set({ cursor_blink }))}
  {@render toggle(t('settings-images'), terminal.images, (images) => set({ images }), t('settings-images-detail'))}
</Section>
<Section title={t('settings-section-scroll')}>
  {@render number(t('settings-scrollback'), terminal.scrollback, t('settings-unit-lines'), 0, 100000, (scrollback) => set({ scrollback }), t('settings-scrollback-detail'), 1000)}
  {@render number(t('settings-scroll-speed'), terminal.scroll_speed, t('settings-unit-times'), 0.1, 10, (scroll_speed) => set({ scroll_speed }), undefined, 0.1)}
  {@render number(t('settings-scroll-fast'), terminal.scroll_fast, t('settings-unit-times'), 1, 20, (scroll_fast) => set({ scroll_fast }), t('settings-scroll-fast-detail'), 0.5)}
  {@render number(t('settings-scroll-programs'), terminal.scroll_programs, t('settings-unit-times'), 0.1, 10, (scroll_programs) => set({ scroll_programs }), t('settings-scroll-programs-detail'), 0.1)}
  {@render toggle(t('settings-scroll-input'), terminal.scroll_on_input, (scroll_on_input) => set({ scroll_on_input }))}
</Section>
<Section title={t('settings-section-keys')}>
  {@render toggle(t('settings-shift-enter'), terminal.shift_enter_newline, (on) => set({ shift_enter_newline: on }), t('settings-shift-enter-detail'))}
  {@render toggle(t('settings-yen'), terminal.yen_as_backslash, (on) => set({ yen_as_backslash: on }), t('settings-yen-detail'))}
  {@render toggle(t('settings-hide-pointer'), terminal.hide_pointer, (hide_pointer) => set({ hide_pointer }))}
  {@render toggle(t('settings-option'), terminal.option_as_alt, (on) => set({ option_as_alt: on }), t('settings-option-detail'))}
</Section>
<Section title={t('settings-section-copy')}>
  <Row label={t('settings-separators')} detail={t('settings-separators-detail')}>
    <ValueField label={t('settings-separators')} value={terminal.word_separators} commit={(word_separators) => set({ word_separators })} />
  </Row>
  {@render toggle(t('settings-copy-select'), terminal.copy_on_select, (on) => set({ copy_on_select: on }))}
  {@render toggle(t('settings-paste-right'), terminal.paste_on_right_click, (on) => set({ paste_on_right_click: on }))}
  {@render toggle(t('settings-paste-middle'), terminal.paste_on_middle_click, (on) => set({ paste_on_middle_click: on }))}
  {@render toggle(t('settings-trim'), terminal.trim_indent_on_copy, (on) => set({ trim_indent_on_copy: on }), t('settings-trim-detail'))}
  {@render toggle(t('settings-program-copy'), terminal.program_can_copy, (on) => set({ program_can_copy: on }), t('settings-program-copy-detail'))}
</Section>
