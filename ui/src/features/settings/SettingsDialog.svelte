<script lang="ts">
  import { onMount } from 'svelte';
  import { getFormat, getHost, getPlugins, getSettings, getTranslate, getWorkspace } from '../../app/context.ts';
  import Button from '../../components/Button.svelte';
  import PagesDialog from '../../components/PagesDialog.svelte';
  import SelectField from '../../components/SelectField.svelte';
  import Switch from '../../components/Switch.svelte';
  import ValueField from '../../components/ValueField.svelte';
  import type { AppearanceConfig, GeneralConfig, TerminalConfig } from '../../domain/config.ts';
  import { projectLabel } from '../../domain/workspace.ts';
  import AppearancePage from './AppearancePage.svelte';
  import NotificationsPage from './NotificationsPage.svelte';
  import { planned, type PlannedPage } from './planned.ts';
  import PlannedPageView from './PlannedPage.svelte';
  import PluginsPage from './PluginsPage.svelte';
  import ProjectPage from './ProjectPage.svelte';
  import Row from './Row.svelte';
  import Section from './Section.svelte';

  type Page = 'general' | 'appearance' | 'terminal' | 'notifications' | 'plugins' | 'project' | PlannedPage;
  /** 設定の画面。変えたものは、すぐに保存して反映する。project は、設定の対象（null なら、すべてのプロジェクト）。 */
  let { page = 'general', project = null, onClose }: { page?: Page; project?: number | null; onClose: () => void } = $props();
  const t = getTranslate();
  const format = getFormat();
  const settings = getSettings();
  const installed = getPlugins();
  const version = getHost().version();
  // 中のターミナルで設定ファイルやプラグインを直したときは、窓に戻ってこないので、読み直されていない
  onMount(() => {
    void settings.reload();
    void installed.load();
  });
  const { general, appearance, terminal } = $derived(settings.config);
  const projects = $derived(getWorkspace().board.projects);
  const chosen = $derived(projects.find(({ id }) => id === project));
  const plugins = $derived({ id: 'plugins', label: t('settings-page-plugins'), icon: 'plug', group: t('settings-group-more') } as const);
  const everywhere = $derived([
    { id: 'general', label: t('settings-page-general'), icon: 'sliders', group: t('settings-group-app') },
    { id: 'appearance', label: t('settings-page-appearance'), icon: 'eye', group: t('settings-group-app') },
    { id: 'terminal', label: t('settings-page-terminal'), icon: 'terminal', group: t('settings-group-app') },
    { id: 'notifications', label: t('settings-page-notifications'), icon: 'bell', group: t('settings-group-app') },
    { id: 'shortcuts', label: t('settings-page-shortcuts'), icon: 'keyboard', group: t('settings-group-app') },
    plugins,
  ] as const);
  const inProject = $derived([{ id: 'project', label: t('settings-page-project'), icon: 'folder', group: t('settings-group-project') }, plugins] as const);
  // 一覧が読み直されただけで作り直すと、見ていた所が一番上に戻る
  const scoped = $derived(!!chosen);
  const pages = $derived(scoped ? [...inProject] : [...everywhere]);
  /** 対象を変えて、開いていた分類が無くなったら、先頭の分類にする */
  function choose(id: number | null) {
    project = id;
    if (!pages.some((one) => one.id === page)) page = pages[0].id;
  }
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
  {pages}
  bind:page
  {onClose}
>
  {#snippet tools()}
    <SelectField
      inline
      label={t('settings-scope')}
      bind:value={() => chosen?.id ?? null, choose}
      options={[{ value: null, label: t('settings-scope-all') }, ...projects.map((one) => ({ value: one.id, label: projectLabel(one, projects) }))]}
    />
  {/snippet}
  {#if settings.error}<p role="alert">{format(settings.error.key, settings.error.args)}</p>{/if}
  {#if page === 'general'}
    <Section title={t('settings-section-language')}>
      <Row label={t('settings-language')} detail={t('settings-language-detail')}>
        <SelectField
          inline
          label={t('settings-language')}
          bind:value={() => general.language, (language) => void setGeneral({ language })}
          options={[
            { value: 'system', label: t('settings-language-system') },
            { value: 'ja', label: t('settings-language-ja') },
            { value: 'en', label: t('settings-language-en') },
          ]}
        />
      </Row>
    </Section>
    <Section title={t('settings-section-confirm')}>
      {@render toggle(t('settings-confirm-close'), general.confirm_close, (confirm_close) => setGeneral({ confirm_close }))}
    </Section>
    <Section title={t('settings-section-file')}>
      <Row label={t('settings-file')} detail={t('settings-file-detail')}><Button label={t('settings-file-open')} size="small" onclick={settings.open} /></Row>
    </Section>
    <Section title={t('settings-section-cli')}>
      <Row label={t('settings-cli')} detail={t('settings-cli-detail')}><kbd>{t('settings-cli-help')}</kbd></Row>
    </Section>
    <!-- 配布先と署名が決まるまで、見た目だけ。確かめには行かない -->
    <Section title={t('settings-section-update')}>
      <Row label={t('settings-version')} soon={t('settings-update-soon')}>
        <span>{#await version then version}{version}{/await}</span>
        <Button label={t('settings-update-check')} size="small" disabled />
      </Row>
      <Row label={t('settings-update-auto')} detail={t('settings-update-auto-detail')} soon={t('settings-update-soon')}><Switch label={t('settings-update-auto')} checked={false} disabled /></Row>
    </Section>
  {:else if page === 'appearance'}
    <AppearancePage>
      <Section title={t('settings-section-background')}>
        <Row label={t('settings-background')} detail={appearance.background_image.split('/').at(-1) || t('settings-background-none')}>
          <div class="buttons">
            {#if appearance.background_image}<Button label={t('settings-background-remove')} size="small" onclick={() => void setAppearance({ background_image: '' })} />{/if}
            <Button label={t('settings-background-choose')} size="small" onclick={() => void settings.chooseBackground()} />
          </div>
        </Row>
        {#if appearance.background_image}
          {@render number(t('settings-background-strength'), appearance.background_strength, t('settings-unit-percent'), 0, 100, (background_strength) => setAppearance({ background_strength }), undefined, 5)}
        {/if}
        {@render number(t('settings-transparency'), appearance.transparency, t('settings-unit-percent'), 0, 90, (transparency) => setAppearance({ transparency }), t('settings-transparency-detail'), 5)}
      </Section>
      <Section>
        {@render number(t('settings-zoom'), appearance.zoom, t('settings-unit-percent'), 50, 200, (zoom) => setAppearance({ zoom }), t('settings-zoom-detail'), 10)}
        {@render toggle(t('settings-animation'), appearance.animation, (animation) => setAppearance({ animation }), t('settings-animation-detail'))}
        <Row label={t('settings-marks')}>
          <SelectField
            inline
            label={t('settings-marks')}
            bind:value={() => appearance.status_marks, (status_marks) => void setAppearance({ status_marks })}
            options={[
              { value: 'dot', label: t('settings-marks-dot') },
              { value: 'symbol', label: t('settings-marks-symbol') },
            ]}
          />
        </Row>
        {@render toggle(t('settings-tab-names'), appearance.tab_names, (tab_names) => setAppearance({ tab_names }), t('settings-tab-names-detail'))}
        {@render toggle(t('settings-dim'), appearance.dim_unused, (dim_unused) => setAppearance({ dim_unused }), t('settings-dim-detail'))}
      </Section>
    </AppearancePage>
  {:else if page === 'notifications'}
    <NotificationsPage />
  {:else if page === 'terminal'}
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
      {@render toggle(t('settings-copy-select'), terminal.copy_on_select, (on) => setTerminal({ copy_on_select: on }))}
      {@render toggle(t('settings-paste-right'), terminal.paste_on_right_click, (on) => setTerminal({ paste_on_right_click: on }))}
      {@render toggle(t('settings-paste-middle'), terminal.paste_on_middle_click, (on) => setTerminal({ paste_on_middle_click: on }))}
      {@render toggle(t('settings-trim'), terminal.trim_indent_on_copy, (on) => setTerminal({ trim_indent_on_copy: on }), t('settings-trim-detail'))}
      {@render toggle(t('settings-program-copy'), terminal.program_can_copy, (on) => setTerminal({ program_can_copy: on }), t('settings-program-copy-detail'))}
    </Section>
  {:else}
    {#if chosen}<p class="note">{t('settings-project-note', { project: projectLabel(chosen, projects) })}</p>{/if}
    {#if page === 'plugins'}
      <PluginsPage project={chosen?.id ?? null} />
    {:else if page === 'shortcuts'}
      <p class="note">{t('settings-shortcuts-note')}</p>
      <PlannedPageView rows={planned(t)} />
    {:else if chosen}
      {#key chosen.id}<ProjectPage project={chosen} />{/key}
    {/if}
  {/if}
</PagesDialog>

<style>
  .buttons {
    display: flex;
    gap: var(--space-2);
  }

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

  /* 下へ送っていても、保存の失敗が見えるように */
  [role='alert'] {
    position: sticky;
    top: 0;
    z-index: 1;
    white-space: pre-wrap;
    padding-block: var(--space-2);
    background: var(--panel);
  }

  p.note {
    margin-block-end: var(--space-3);
    color: var(--muted);
    line-height: 1.5;
  }
</style>
