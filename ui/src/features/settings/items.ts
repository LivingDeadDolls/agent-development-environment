import type { AppContext } from '../../app/context.ts';
import type { Found, Source } from '../../app/sources.ts';
import type { IconName } from '../../components/icons.ts';
import type { MessageCall } from '../../domain/messages.gen.ts';
import type { Plugin } from '../../domain/plugin.ts';
import type { Sought } from '../../domain/search.ts';
import type { Translate } from '../../domain/translate.ts';
import { themeChange, themeChoices } from './theme-choices.ts';

/** 設定の分類 */
export type Page = 'general' | 'appearance' | 'terminal' | 'editor' | 'changes' | 'browser' | 'chat' | 'notifications' | 'worktree' | 'shortcuts' | 'quick' | 'plugins' | 'project' | 'environment';

/** 設定の画面の、見せる所。 */
export interface Place {
  page: Page;
  /** 対象のプロジェクト。無ければ、すべてのプロジェクト */
  project?: number;
  /** 詳細を開くプラグイン */
  plugin?: string;
  /** 見せる項目（行の data-item。標準の項目では、画面に出ている名前）。今の設定では出ない行もあるので、無ければ次のものを見せる */
  items?: string[];
}

/** 差し込む値の無い文 */
type Plain = Extract<MessageCall, [string]>[0];

export const PAGES = {
  general: { label: 'settings-page-general', icon: 'sliders' },
  appearance: { label: 'settings-page-appearance', icon: 'eye' },
  terminal: { label: 'settings-page-terminal', icon: 'terminal' },
  editor: { label: 'settings-page-editor', icon: 'file' },
  changes: { label: 'settings-page-changes', icon: 'branch' },
  browser: { label: 'settings-page-browser', icon: 'globe' },
  chat: { label: 'settings-page-chat', icon: 'chat' },
  notifications: { label: 'settings-page-notifications', icon: 'bell' },
  worktree: { label: 'settings-page-worktree', icon: 'files' },
  shortcuts: { label: 'settings-page-shortcuts', icon: 'keyboard' },
  quick: { label: 'settings-page-quick', icon: 'play' },
  plugins: { label: 'settings-page-plugins', icon: 'plug' },
  project: { label: 'settings-page-project', icon: 'folder' },
  environment: { label: 'settings-page-environment', icon: 'list' },
} as const satisfies Record<Page, { label: Plain; icon: IconName }>;

/**
 * 標準の項目の全部: 分類、名前、設定ファイルでの名前（無ければ、英語の言葉）、別の言い方。
 * 探すのに使う。項目を足したら、ここにも 1 行足す（画面にある項目がここに無いと、untranslated.test.ts が落ちる）。
 */
export const ITEMS: [page: Page, label: Plain, key: string, words?: Plain][] = [
  ['general', 'settings-language', 'general.language', 'settings-language-words'],
  ['general', 'settings-confirm-close', 'general.confirm_close', 'settings-confirm-close-words'],
  ['general', 'settings-archive-after', 'tasks.archive_after', 'settings-archive-after-words'],
  ['general', 'settings-states', 'tasks.states', 'settings-states-words'],
  ['general', 'settings-quit-twice', 'general.quit_twice', 'settings-quit-twice-words'],
  ['general', 'settings-file', 'config.toml', 'settings-file-words'],
  ['general', 'settings-cli', 'cli', 'settings-cli-words'],
  ['general', 'settings-cli-outside', 'cli path install', 'settings-cli-words'],
  ['general', 'settings-version', 'version update', 'settings-version-words'],
  ['general', 'settings-update-auto', 'general.check_updates', 'settings-version-words'],
  ['appearance', 'settings-theme', 'appearance.theme', 'settings-theme-words'],
  ['appearance', 'settings-theme-for-light', 'appearance.light_theme', 'settings-theme-words'],
  ['appearance', 'settings-theme-for-dark', 'appearance.dark_theme', 'settings-theme-words'],
  ['appearance', 'settings-theme-create', 'themes', 'settings-theme-words'],
  ['appearance', 'settings-background', 'appearance.background_image', 'settings-background-words'],
  ['appearance', 'settings-background-strength', 'appearance.background_strength', 'settings-background-words'],
  ['appearance', 'settings-transparency', 'appearance.transparency', 'settings-transparency-words'],
  ['appearance', 'settings-zoom', 'appearance.zoom', 'settings-zoom-words'],
  ['appearance', 'settings-animation', 'appearance.animation'],
  ['appearance', 'settings-marks', 'appearance.status_marks', 'settings-marks-words'],
  ['appearance', 'settings-tab-names', 'appearance.tab_names', 'settings-tab-names-words'],
  ['appearance', 'settings-dim', 'appearance.dim_unused', 'settings-dim-words'],
  ['terminal', 'settings-shell', 'terminal.shell', 'settings-shell-words'],
  ['terminal', 'settings-shell-args', 'terminal.shell_args', 'settings-shell-words'],
  ['terminal', 'settings-restore', 'terminal.restore_screen', 'settings-restore-words'],
  ['terminal', 'settings-access', '', 'settings-access-words'],
  ['terminal', 'settings-import', 'config.import', 'settings-import-words'],
  ['terminal', 'settings-font', 'terminal.font', 'settings-font-words'],
  ['terminal', 'settings-font-size', 'terminal.font_size', 'settings-font-size-words'],
  ['terminal', 'settings-font-weight', 'terminal.font_weight', 'settings-font-weight-words'],
  ['terminal', 'settings-bold-weight', 'terminal.bold_weight', 'settings-font-weight-words'],
  ['terminal', 'settings-ligatures', 'terminal.ligatures', 'settings-ligatures-words'],
  ['terminal', 'settings-line-height', 'terminal.line_height', 'settings-line-height-words'],
  ['terminal', 'settings-padding', 'terminal.padding', 'settings-padding-words'],
  ['terminal', 'settings-contrast', 'terminal.contrast', 'settings-contrast-words'],
  ['terminal', 'settings-bright-bold', 'terminal.bright_bold'],
  ['terminal', 'settings-cursor', 'terminal.cursor'],
  ['terminal', 'settings-cursor-blink', 'terminal.cursor_blink'],
  ['terminal', 'settings-images', 'terminal.images', 'settings-images-words'],
  ['terminal', 'settings-scrollback', 'terminal.scrollback', 'settings-scrollback-words'],
  ['terminal', 'settings-scroll-speed', 'terminal.scroll_speed', 'settings-scroll-words'],
  ['terminal', 'settings-scroll-fast', 'terminal.scroll_fast', 'settings-scroll-words'],
  ['terminal', 'settings-scroll-programs', 'terminal.scroll_programs', 'settings-scroll-words'],
  ['terminal', 'settings-scroll-input', 'terminal.scroll_on_input'],
  ['terminal', 'settings-shift-enter', 'terminal.shift_enter_newline'],
  ['terminal', 'settings-yen', 'terminal.yen_as_backslash', 'settings-yen-words'],
  ['terminal', 'settings-hide-pointer', 'terminal.hide_pointer', 'settings-hide-pointer-words'],
  ['terminal', 'settings-option', 'terminal.option_as_alt', 'settings-option-words'],
  ['terminal', 'settings-separators', 'terminal.word_separators', 'settings-separators-words'],
  ['terminal', 'settings-copy-select', 'terminal.copy_on_select', 'settings-copy-words'],
  ['terminal', 'settings-paste-right', 'terminal.paste_on_right_click', 'settings-paste-words'],
  ['terminal', 'settings-paste-middle', 'terminal.paste_on_middle_click', 'settings-paste-words'],
  ['terminal', 'settings-trim', 'terminal.trim_indent_on_copy', 'settings-trim-words'],
  ['terminal', 'settings-program-copy', 'terminal.program_can_copy', 'settings-copy-words'],
  ['editor', 'settings-autosave', 'editor.autosave', 'settings-autosave-words'],
  ['editor', 'settings-autosave-delay', 'editor.autosave_delay', 'settings-autosave-words'],
  ['editor', 'settings-final-newline', 'editor.final_newline', 'settings-final-newline-words'],
  ['editor', 'settings-font', 'editor.font', 'settings-font-words'],
  ['editor', 'settings-font-size', 'editor.font_size', 'settings-font-size-words'],
  ['editor', 'settings-wrap', 'editor.wrap', 'settings-wrap-words'],
  ['editor', 'settings-minimap', 'editor.minimap', 'settings-minimap-words'],
  ['editor', 'settings-vim', 'editor.vim', 'settings-vim-words'],
  ['editor', 'settings-whitespace', 'editor.whitespace', 'settings-whitespace-words'],
  ['editor', 'settings-markdown', 'editor.markdown', 'settings-markdown-words'],
  ['editor', 'file-show-hidden', 'files.hidden', 'file-show-words'],
  ['editor', 'file-show-ignored', 'files.ignored', 'file-show-words'],
  ['changes', 'settings-diff-colors', 'changes.colors', 'settings-diff-colors-words'],
  ['changes', 'settings-fetch', 'changes.fetch', 'settings-fetch-words'],
  ['changes', 'settings-writer', 'changes.writer', 'settings-writer-words'],
  ['changes', 'settings-message-style', 'changes.message_style', 'settings-writer-words'],
  ['changes', 'settings-message-note', 'changes.message_note', 'settings-writer-words'],
  ['browser', 'settings-browser-search', 'browser.search', 'settings-browser-search-words'],
  ['browser', 'settings-browser-home', 'browser.home', 'settings-browser-home-words'],
  ['browser', 'settings-browser-zoom', 'browser.zoom', 'settings-zoom-words'],
  ['browser', 'settings-browser-links', 'browser.links', 'settings-browser-links-words'],
  ['browser', 'settings-browser-link-menu', 'browser.link_menu', 'settings-browser-links-words'],
  ['browser', 'settings-browser-link-preview', 'browser.link_preview', 'settings-browser-links-words'],
  ['browser', 'settings-browser-profile', 'browser.profile', 'settings-browser-profile-words'],
  ['browser', 'settings-browser-profile-add', 'browser profile add', 'settings-browser-profile-words'],
  ['browser', 'settings-browser-clear', 'cookie cache', 'settings-browser-clear-words'],
  ['browser', 'settings-browser-automation', 'browser.automation', 'settings-browser-automation-words'],
  ['chat', 'settings-chat-follow-up', 'chat.follow_up', 'settings-chat-follow-up-words'],
  ['chat', 'settings-chat-suggest', 'chat.suggest', 'settings-chat-suggest-words'],
  ['chat', 'settings-chat-after-limit', 'chat.continue_after_limit', 'settings-chat-continue-words'],
  ['chat', 'settings-chat-after-restart', 'chat.continue_after_restart', 'settings-chat-continue-words'],
  ['notifications', 'tab-blocked', 'notifications.blocked', 'settings-notice-words'],
  ['notifications', 'tab-done', 'notifications.done', 'settings-notice-words'],
  ['notifications', 'tab-error', 'notifications.error', 'settings-notice-words'],
  ['notifications', 'settings-notice-active', 'notifications.active', 'settings-notice-words'],
  ['notifications', 'settings-notice-inactive', 'notifications.inactive', 'settings-notice-words'],
  ['notifications', 'settings-notice-sound', 'notifications.sound', 'settings-notice-sound-words'],
  ['notifications', 'settings-notice-content', 'notifications.content', 'settings-notice-words'],
  ['notifications', 'settings-notice-badge', 'notifications.badge', 'settings-notice-words'],
  ['notifications', 'settings-notice-allow', 'permission', 'settings-notice-words'],
  ['worktree', 'settings-worktree-create', 'worktree.create', 'settings-worktree-words'],
  ['worktree', 'settings-worktree-base', 'worktree.base', 'settings-worktree-words'],
  ['worktree', 'settings-worktree-place', 'worktree.place', 'settings-worktree-words'],
  ['worktree', 'settings-worktree-prefix', 'worktree.prefix', 'settings-worktree-words'],
  ['worktree', 'settings-worktree-tidy', 'worktree.tidy_days', 'settings-worktree-words'],
  ['quick', 'settings-quick-add', 'quick command script add', 'settings-quick-words'],
  ['plugins', 'settings-plugin-add', 'plugin add install'],
  ['project', 'settings-project-name', 'project rename', 'settings-project-name-words'],
  ['project', 'settings-project-folder', 'project folder path', 'settings-project-folder-words'],
  ['project', 'settings-project-icon', 'project icon', 'settings-project-icon-words'],
  ['project', 'settings-project-profile', 'browser profile', 'settings-browser-profile-words'],
  ['project', 'settings-project-automation', 'browser automation', 'settings-browser-automation-words'],
  ['project', 'settings-project-message', 'changes.message_note', 'settings-writer-words'],
  ['project', 'settings-format', 'editor.format', 'settings-format-words'],
  ['environment', 'settings-env-add', 'environment variables dotenv', 'settings-env-words'],
];

export interface Item extends Sought {
  id: string;
  icon: IconName;
  place: Place;
}

/** 項目（行の data-item）の、設定ファイルでの場所。`terminal.font_size` なら ['terminal', 'font_size']。設定ファイルの値でないものなら undefined */
export function placeOf(t: Translate, item: string): string[] | undefined {
  const say = t as (key: Plain) => string;
  const [, , key] = ITEMS.find(([, label]) => say(label) === item) ?? [];
  // 選んだ画像は、専用のボタンで外す
  return key?.includes('.') && !['config.toml', 'appearance.background_image'].includes(key) ? key.split('.') : undefined;
}

/** 名前は `terminal.font_size` のようなものなので、区切った言葉でも見つかるようにする */
const wordsOf = (key: string, more = '') => `${key} ${key.split(/[._]/).join(' ')} ${more}`;

/**
 * 探せる項目の全部。プラグインの設定は、有効なものだけ。project は、いま選んでいるプロジェクト。
 * scope は、設定の対象にしているプロジェクト。そこで変えられるものは、対象を変えずに見せる（全体の値を、間違えて変えないように）。
 */
export function itemsOf(t: Translate, plugins: Plugin[], project: number | null, scope: number | null = null): Item[] {
  // 候補が多すぎて、t の型では確かめきれない（キーは、表の型で確かめてある）
  const say = t as (key: Plain) => string;
  const ofProject = (page: Page) => page === 'project' || page === 'environment';
  const listed = ITEMS.filter(([page]) => !ofProject(page) || project !== null);
  const standard = listed.map(([page, label, key, words], i): Item => {
    const name = say(label);
    // 出ていなければ、同じ分類の、すぐ上の項目（背景画像の濃さなら、背景画像）
    const target = ofProject(page) ? project : page === 'quick' || page === 'worktree' ? scope : null;
    const items = listed.slice(0, i + 1).filter(([other]) => other === page).toReversed().map(([, label]) => say(label));
    return {
      // エディターにも、ターミナルと同じ名前の項目がある
      id: `${page}.${label}`,
      label: name,
      detail: t(PAGES[page].label),
      words: wordsOf(key, words && say(words)),
      icon: PAGES[page].icon,
      place: { page, items, ...(target !== null && { project: target }) },
    };
  });
  const own = plugins.flatMap(({ id, name, enabled, settings }): Item[] => [
    { id, label: name, detail: t('settings-page-plugins'), words: wordsOf(`plugins.${id}`), icon: 'plug', place: { page: 'plugins', plugin: id } },
    ...(enabled ? settings : []).map((setting): Item => {
      const item = `${id}.${setting.key}`;
      const place: Place = { page: 'plugins', items: [item], ...(scope !== null && setting.project ? { project: scope } : { plugin: id }) };
      return { id: item, label: setting.title, detail: name, words: wordsOf(`plugins.${item}`), icon: 'plug', place };
    }),
  ]);
  return [...standard, ...own];
}

/** 探す画面に出す、設定の項目。show は、設定の画面を開いて、その項目を見せる。テーマは、探す画面の中で変えられる。 */
export function settingItems({ format, plugins, settings, workspace }: AppContext, show: (place: Place) => void): Source {
  const t = format as Translate;
  function themes(): Found[] {
    const { options, now } = themeChoices(t, settings.config, plugins.all);
    return options.map(({ value, label, colors }) => ({ id: value, label, colors, icon: value === now ? 'check' : 'eye', run: () => settings.set('appearance', themeChange(value)) }));
  }
  return {
    id: 'setting',
    title: () => t('palette-settings'),
    load: () => [
      { id: 'theme', label: t('palette-theme'), words: wordsOf('change theme', t('settings-theme-words')), icon: 'eye', next: themes },
      ...itemsOf(t, plugins.all, workspace.project).map(({ place, ...item }): Found => ({ ...item, run: () => show(place) })),
    ],
  };
}
