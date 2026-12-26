<script lang="ts">
  import { onMount, untrack } from 'svelte';
  import { getFormat, getHost, getPlugins, getReadings, getSettings, getTranslate, getWorkspace } from '../../app/context.ts';
  import Button from '../../components/Button.svelte';
  import CodeBlock from '../../components/CodeBlock.svelte';
  import FileField from '../../components/FileField.svelte';
  import PagesDialog from '../../components/PagesDialog.svelte';
  import ProjectImage from '../../components/ProjectImage.svelte';
  import SearchField from '../../components/SearchField.svelte';
  import SelectField from '../../components/SelectField.svelte';
  import Switch from '../../components/Switch.svelte';
  import ValueField from '../../components/ValueField.svelte';
  import type { AppearanceConfig, GeneralConfig, TerminalConfig } from '../../domain/config.ts';
  import { find } from '../../domain/search.ts';
  import type { Shortcut } from '../../domain/shortcut.ts';
  import { projectLabels } from '../../domain/workspace.ts';
  import AppearancePage from './AppearancePage.svelte';
  import BranchPage from './BranchPage.svelte';
  import BrowserPage from './BrowserPage.svelte';
  import EditorPage from './EditorPage.svelte';
  import { itemsOf, PAGES, shortcutItems, type Page, type Place } from './items.ts';
  import NotificationsPage from './NotificationsPage.svelte';
  import PluginsPage from './PluginsPage.svelte';
  import ProjectPage from './ProjectPage.svelte';
  import Row from './Row.svelte';
  import Section from './Section.svelte';
  import ShortcutsPage from './ShortcutsPage.svelte';
  import SkillRow from './SkillRow.svelte';
  import UpdateSection from './UpdateSection.svelte';
  import WorktreePage from './WorktreePage.svelte';

  /** 設定の画面。変えたものは、すぐに保存して反映する。at は、開いたときに見せる所。 */
  let { at = { page: 'general' }, onClose }: { at?: Place; onClose: () => void } = $props();
  let page = $state(untrack(() => at.page));
  /** 設定の対象（null なら、すべてのプロジェクト） */
  let project = $state(untrack(() => at.project ?? null));
  /** 詳細を開いているプラグイン */
  let plugin = $state(untrack(() => at.plugin ?? null));
  let subpage = $state(untrack(() => at.subpage ?? null));
  const t = getTranslate();
  const format = getFormat();
  const host = getHost();
  const settings = getSettings();
  const installed = getPlugins();
  // 中のターミナルで設定ファイルやプラグインを直したときは、窓に戻ってこないので、読み直されていない
  onMount(() => {
    void settings.reload();
    void installed.load();
  });
  const { general, appearance, terminal } = $derived(settings.config);
  /** 背景画像のファイルの名前 */
  const backdrop = $derived(appearance.background_image.split('/').at(-1) ?? '');
  const projects = $derived(getWorkspace().board.projects);
  const labels = $derived(projectLabels(projects));
  const chosen = $derived(projects.find(({ id }) => id === project));
  // 一覧が読み直されただけで作り直すと、見ていた所が一番上に戻る
  const scoped = $derived(!!chosen);
  const pages = $derived.by(() => {
    const list = (group: string, ...ids: Page[]) => ids.map((id) => ({ id, label: t(PAGES[id].label), icon: PAGES[id].icon, group }));
    const own = scoped ? list(t('settings-group-project'), 'project', 'worktree', 'branch') : list(t('settings-group-app'), 'general', 'appearance', 'terminal', 'editor', 'browser', 'worktree', 'branch', 'notifications', 'shortcuts');
    return [...own, ...list(t('settings-group-more'), 'plugins')];
  });
  /** 対象を変えて、開いていた分類が無くなったら、先頭の分類にする */
  function choose(id: number | null) {
    project = id;
    if (!pages.some((one) => one.id === page)) page = pages[0].id;
  }

  let dialog: ReturnType<typeof PagesDialog>;
  let query = $state('');
  // 検索結果とショートカットのページで同じ一覧を使う。後から届いた古い表には戻さない
  let shortcuts = $state.raw<Shortcut[]>([]);
  let requested = 0;
  async function loadShortcuts() {
    const turn = ++requested;
    const all = await settings.shortcuts();
    if (turn === requested) shortcuts = all;
  }
  $effect(() => {
    void [settings.config, installed.all];
    void loadShortcuts();
  });
  const readings = getReadings();
  const items = $derived([...itemsOf(t, installed.all, project, project), ...shortcutItems(format, shortcuts)]);
  const found = $derived(query.trim() ? find(items, query, readings.all) : null);
  $effect(() => {
    const names = items.map(({ label }) => label);
    untrack(() => void readings.learn(names));
  });
  // 「検索…」のキー（⌘F）は、開いている間は、ここの検索欄のもの
  onMount(() => host.onMenu((command) => command === 'find' && document.querySelectorAll('dialog[open]').length === 1 && dialog.focusSearch()));
  /** 見つけたものへ移った回数。分類の中身を作り直して、編集の途中の画面（テーマなど）から戻す */
  let moves = $state(0);
  function go(place: Place) {
    [page, project, plugin, subpage] = [place.page, place.project ?? null, place.plugin ?? null, place.subpage ?? null];
    moves++;
    if (place.items) void dialog.reveal(place.items);
  }
  onMount(() => void (at.items && dialog.reveal(at.items)));
  function onkeydown(event: KeyboardEvent) {
    // 日本語を変換している途中のキー（FindBar.svelte と同じ）
    if (event.isComposing || event.keyCode === 229) return;
    if (event.key === 'Enter' && found?.length) go(found[0].place);
    // 打ってあるときの Escape は、消すだけにする
    else if (event.key === 'Escape' && query) query = '';
    else return;
    event.preventDefault();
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

{#snippet results()}
  {#each found ?? [] as { id, label, detail, place } (id)}
    <button type="button" tabindex="0" class="found" onclick={() => go(place)}><span>{label}</span><small>{detail}</small></button>
  {:else}
    <p class="note" role="status">{t('settings-search-none')}</p>
  {/each}
{/snippet}

<PagesDialog
  bind:this={dialog}
  results={found ? results : undefined}
  title={t('settings-title')}
  label={t('settings-pages')}
  close={t('dialog-close')}
  {pages}
  bind:page
  {onClose}
>
  {#snippet search()}<SearchField label={t('settings-search')} bind:value={query} {onkeydown} />{/snippet}
  {#snippet tools()}
    <SelectField
      inline
      label={t('settings-scope')}
      bind:value={() => chosen?.id ?? null, choose}
      options={[{ value: null, label: t('settings-scope-all') }, ...projects.map(({ id }) => ({ value: id, label: labels.get(id)! }))]}
    />
  {/snippet}
  {#if settings.error}<p role="alert">{format(settings.error.key, settings.error.args)}</p>{/if}
  {#key moves}
  {#if page === 'general'}
    <!-- 英語を出すのはリリースのとき。それまでは見た目だけ -->
    <Section title={t('settings-section-language')}>
      <Row label={t('settings-language')} soon={t('settings-language-soon')}>
        <SelectField inline label={t('settings-language')} value="ja" options={[{ value: 'ja', label: t('settings-language-ja') }]} />
      </Row>
    </Section>
    <Section title={t('settings-section-confirm')}>
      {@render toggle(t('settings-confirm-close'), general.confirm_close, (confirm_close) => setGeneral({ confirm_close }))}
    </Section>
    <Section title={t('settings-section-file')}>
      <Row label={t('settings-file')} detail={t('settings-file-detail')}><Button label={t('settings-file-open')} size="small" onclick={settings.open} /></Row>
    </Section>
    <Section title={t('settings-section-cli')}>
      <Row label={t('settings-cli')} detail={t('settings-cli-detail')}>
        {#snippet wide()}<CodeBlock text={t('settings-cli-help')} label={t('code-copy')} copied={t('code-copied')} oncopy={() => host.copy(t('settings-cli-help'))} />{/snippet}
      </Row>
      <SkillRow />
    </Section>
    <UpdateSection />
  {:else if page === 'appearance'}
    <AppearancePage>
      <Section title={t('settings-section-background')}>
        <Row label={t('settings-background')} detail={t('settings-background-detail')}>
          <FileField
            label={t('settings-background')}
            value={backdrop}
            placeholder={t('settings-image-none')}
            chooseLabel={t('settings-image-choose')}
            clearLabel={t('settings-image-remove')}
            onchoose={() => void settings.chooseBackground()}
            onclear={() => void setAppearance({ background_image: '' })}
          >
            {#if backdrop && settings.background}<ProjectImage src={settings.background} name={backdrop} />{/if}
          </FileField>
        </Row>
        {#if appearance.background_image}
          {@render number(t('settings-background-strength'), appearance.background_strength, t('settings-unit-percent'), 0, 100, (background_strength) => setAppearance({ background_strength }), undefined, 5)}
        {/if}
        {@render number(t('settings-transparency'), appearance.transparency, t('settings-unit-percent'), 0, 90, (transparency) => setAppearance({ transparency }), t('settings-transparency-detail'), 5)}
      </Section>
      <Section>
        {@render number(t('settings-zoom'), appearance.zoom, t('settings-unit-percent'), 50, 200, (zoom) => setAppearance({ zoom }), t('settings-zoom-detail'), 10)}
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
        {@render toggle(t('settings-animation'), appearance.animation, (animation) => setAppearance({ animation }), t('settings-animation-detail'))}
        {@render toggle(t('settings-tab-names'), appearance.tab_names, (tab_names) => setAppearance({ tab_names }), t('settings-tab-names-detail'))}
        {@render toggle(t('settings-dim'), appearance.dim_unused, (dim_unused) => setAppearance({ dim_unused }), t('settings-dim-detail'))}
      </Section>
    </AppearancePage>
  {:else if page === 'editor'}
    <EditorPage />
  {:else if page === 'browser'}
    <BrowserPage />
  {:else if page === 'notifications'}
    <NotificationsPage />
  {:else if page === 'shortcuts'}
    <ShortcutsPage all={shortcuts} load={loadShortcuts} />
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
      {@render number(t('settings-scrollback'), terminal.scrollback, t('settings-unit-lines'), 0, 100000, (scrollback) => setTerminal({ scrollback }), t('settings-scrollback-detail'), 1000)}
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
    {#if page === 'plugins'}
      {#if chosen}<p class="note">{t('settings-project-note', { project: labels.get(chosen.id)! })}</p>{/if}
      <!-- 対象が変わったら、前の値を見せたり新しい対象に書き込んだりしないように、欄ごと作り直す -->
      {#key chosen?.id}
        <PluginsPage project={chosen?.id ?? null} bind:opened={plugin} bind:turned={subpage} />
      {/key}
    {:else if page === 'worktree'}
      {#key chosen?.id}<WorktreePage project={chosen ?? null} />{/key}
    {:else if page === 'branch'}
      {#key chosen?.id}<BranchPage project={chosen ?? null} />{/key}
    {:else if chosen}
      {#key chosen.id}<ProjectPage project={chosen} />{/key}
    {/if}
  {/if}
  {/key}
</PagesDialog>

<style>
  .found {
    flex-direction: column;
    gap: 0;
    align-items: flex-start;
    color: var(--fg);
    overflow-wrap: anywhere;
  }

  small {
    color: var(--muted);
    font-size: var(--text-s);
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

  p.note[role='status'] {
    padding-inline: var(--space-2);
  }

  p.note {
    margin-block-end: var(--space-3);
    color: var(--muted);
    line-height: 1.5;
  }
</style>
