import type { AppContext } from '../../app/context.ts';
import type { Found, Source } from '../../app/sources.ts';
import type { IconName } from '../../components/icons.ts';
import type { MessageCall } from '../../domain/messages.gen.ts';
import type { Plugin } from '../../domain/plugin.ts';
import type { Sought } from '../../domain/search.ts';
import { textOf, type Shortcut } from '../../domain/shortcut.ts';
import type { Format, Translate } from '../../domain/translate.ts';
import { themeChange, themeChoices } from './theme-choices.ts';

/** 設定の分類 */
export type Page = 'general' | 'appearance' | 'terminal' | 'editor' | 'browser' | 'notifications' | 'shortcuts' | 'plugins' | 'project' | 'worktree' | 'branch';

/** 設定の画面の、見せる所。 */
export interface Place {
  page: Page;
  /** 対象のプロジェクト。無ければ、すべてのプロジェクト */
  project?: number;
  /** 詳細を開くプラグイン */
  plugin?: string;
  /** プラグインの設定の子ページ */
  subpage?: string;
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
  browser: { label: 'settings-page-browser', icon: 'globe' },
  notifications: { label: 'settings-page-notifications', icon: 'bell' },
  shortcuts: { label: 'settings-page-shortcuts', icon: 'keyboard' },
  plugins: { label: 'settings-page-plugins', icon: 'plug' },
  project: { label: 'settings-page-project', icon: 'folder' },
  worktree: { label: 'settings-page-worktree', icon: 'tree' },
  branch: { label: 'settings-page-branch', icon: 'branch' },
} as const satisfies Record<Page, { label: Plain; icon: IconName }>;

/**
 * 標準の項目の全部: 分類、名前、設定ファイルでの名前（無ければ、英語の言葉）、別の言い方。
 * 探すのに使う。項目を足したら、ここにも 1 行足す（画面にある項目がここに無いと、untranslated.test.ts が落ちる）。
 */
export const ITEMS: [page: Page, label: Plain, key: string, words?: Plain][] = [
  ['general', 'settings-language', 'general.language', 'settings-language-words'],
  ['general', 'settings-confirm-close', 'general.confirm_close', 'settings-confirm-close-words'],
  ['general', 'settings-file', 'config.toml', 'settings-file-words'],
  ['general', 'settings-cli', 'cli', 'settings-cli-words'],
  ['general', 'settings-skill', 'skills', 'settings-skill-words'],
  ['general', 'settings-version', 'version update', 'settings-version-words'],
  ['general', 'settings-update-auto', 'general.check_updates', 'settings-version-words'],
  ['appearance', 'settings-theme', 'appearance.theme', 'settings-theme-words'],
  ['appearance', 'settings-theme-create', 'themes', 'settings-theme-words'],
  ['appearance', 'settings-background', 'appearance.background_image', 'settings-background-words'],
  ['appearance', 'settings-background-strength', 'appearance.background_strength', 'settings-background-words'],
  ['appearance', 'settings-transparency', 'appearance.transparency', 'settings-transparency-words'],
  ['appearance', 'settings-zoom', 'appearance.zoom', 'settings-zoom-words'],
  ['appearance', 'settings-marks', 'appearance.status_marks', 'settings-marks-words'],
  ['appearance', 'settings-animation', 'appearance.animation'],
  ['appearance', 'settings-tab-names', 'appearance.tab_names', 'settings-tab-names-words'],
  ['appearance', 'settings-dim', 'appearance.dim_unused', 'settings-dim-words'],
  ['terminal', 'settings-shell', 'terminal.shell', 'settings-shell-words'],
  ['terminal', 'settings-font', 'terminal.font', 'settings-font-words'],
  ['terminal', 'settings-font-size', 'terminal.font_size', 'settings-font-size-words'],
  ['terminal', 'settings-line-height', 'terminal.line_height', 'settings-line-height-words'],
  ['terminal', 'settings-padding', 'terminal.padding', 'settings-padding-words'],
  ['terminal', 'settings-scrollback', 'terminal.scrollback', 'settings-scrollback-words'],
  ['terminal', 'settings-cursor', 'terminal.cursor'],
  ['terminal', 'settings-cursor-blink', 'terminal.cursor_blink'],
  ['terminal', 'settings-shift-enter', 'terminal.shift_enter_newline'],
  ['terminal', 'settings-yen', 'terminal.yen_as_backslash', 'settings-yen-words'],
  ['terminal', 'settings-option', 'terminal.option_as_alt', 'settings-option-words'],
  ['terminal', 'settings-copy-select', 'terminal.copy_on_select', 'settings-copy-words'],
  ['terminal', 'settings-paste-right', 'terminal.paste_on_right_click', 'settings-paste-words'],
  ['terminal', 'settings-paste-middle', 'terminal.paste_on_middle_click', 'settings-paste-words'],
  ['terminal', 'settings-trim', 'terminal.trim_indent_on_copy', 'settings-trim-words'],
  ['terminal', 'settings-program-copy', 'terminal.program_can_copy', 'settings-copy-words'],
  ['editor', 'settings-editor', 'general.editor', 'settings-editor-words'],
  ['editor', 'settings-autosave', 'editor.autosave', 'settings-autosave-words'],
  ['editor', 'settings-autosave-delay', 'editor.autosave_delay', 'settings-autosave-words'],
  ['editor', 'settings-font', 'editor.font', 'settings-font-words'],
  ['editor', 'settings-font-size', 'editor.font_size', 'settings-font-size-words'],
  ['editor', 'settings-wrap', 'editor.wrap', 'settings-wrap-words'],
  ['editor', 'settings-whitespace', 'editor.whitespace', 'settings-whitespace-words'],
  ['editor', 'file-show-hidden', 'files.hidden', 'file-show-words'],
  ['editor', 'file-show-ignored', 'files.ignored', 'file-show-words'],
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
  ['notifications', 'tab-blocked', 'notifications.blocked', 'settings-notice-words'],
  ['notifications', 'tab-done', 'notifications.done', 'settings-notice-words'],
  ['notifications', 'tab-error', 'notifications.error', 'settings-notice-words'],
  ['notifications', 'settings-notice-active', 'notifications.active', 'settings-notice-words'],
  ['notifications', 'settings-notice-inactive', 'notifications.inactive', 'settings-notice-words'],
  ['notifications', 'settings-notice-sound', 'notifications.sound', 'settings-notice-sound-words'],
  ['notifications', 'settings-notice-content', 'notifications.content', 'settings-notice-words'],
  ['notifications', 'settings-notice-badge', 'notifications.badge', 'settings-notice-words'],
  ['notifications', 'settings-notice-allow', 'permission', 'settings-notice-words'],
  ['plugins', 'settings-plugin-add', 'plugin add install'],
  ['project', 'settings-project-name', 'project rename', 'settings-project-name-words'],
  ['project', 'settings-project-icon', 'project icon', 'settings-project-icon-words'],
  ['project', 'settings-project-profile', 'browser profile', 'settings-browser-profile-words'],
  ['project', 'settings-project-automation', 'browser automation', 'settings-browser-automation-words'],
  ['worktree', 'settings-worktree-folder', 'worktree.folder', 'settings-worktree-words'],
  ['worktree', 'settings-naming', 'worktree.naming', 'settings-naming-words'],
  ['worktree', 'settings-worktree-setup', 'worktree.setup', 'settings-worktree-words'],
  ['worktree', 'settings-worktree-cleanup', 'worktree.cleanup', 'settings-worktree-words'],
  ['worktree', 'settings-worktree-run', 'worktree.run', 'settings-worktree-words'],
  ['branch', 'settings-worktree-base', 'changes.base', 'settings-worktree-base-words'],
  ['branch', 'settings-naming', 'worktree.branch_naming', 'settings-naming-words'],
];

export interface Item extends Sought {
  id: string;
  icon: Found['icon'];
  /** プラグインのもの */
  plugin?: boolean;
  place: Place;
}

/** 名前は `terminal.font_size` のようなものなので、区切った言葉でも見つかるようにする */
const wordsOf = (key: string, more = '') => `${key} ${key.split(/[._]/).join(' ')} ${more}`;

/**
 * 探せる項目の全部。プラグインの設定は、有効なものだけ。project は、いま選んでいるプロジェクト。
 * scope は、設定の対象にしているプロジェクト。プラグインの設定は、そこで変えられるなら、対象を変えずに見せる（全体の値を、間違えて変えないように）。
 */
export function itemsOf(t: Translate, plugins: Plugin[], project: number | null, scope: number | null = null): Item[] {
  // 候補が多すぎて、t の型では確かめきれない（キーは、表の型で確かめてある）
  const say = t as (key: Plain) => string;
  // 作る場所・ベースブランチ・命名規則には、全体の値もある
  const ofProject = (page: Page, label: Plain) => page === 'project' || (['worktree', 'branch'].includes(page) && (!['settings-worktree-folder', 'settings-worktree-base', 'settings-naming'].includes(label) || scope !== null));
  const listed = ITEMS.filter(([page, label]) => !ofProject(page, label) || project !== null);
  const standard = listed.map(([page, label, key, words], i): Item => {
    const name = say(label);
    // 出ていなければ、同じ分類の、すぐ上の項目（背景画像の濃さなら、背景画像）
    const items = listed.slice(0, i + 1).filter(([other]) => other === page).toReversed().map(([, label]) => say(label));
    return {
      // エディターにも、ターミナルと同じ名前の項目がある
      id: `${page}.${label}`,
      label: name,
      detail: t(PAGES[page].label),
      words: wordsOf(key, words && say(words)),
      icon: PAGES[page].icon,
      place: { page, items, ...(ofProject(page, label) && { project: project! }) },
    };
  });
  // プラグインの名前は標準項目とも重なるので、検索結果の id だけに接頭辞を付ける
  const own = plugins.flatMap(({ id, name, icon: image, enabled, settings, setting_groups }): Item[] => {
    const icon = image ? { image } : 'plug';
    return [
      { id: `plugin:${id}`, label: name, detail: t('settings-page-plugins'), words: wordsOf(`plugins.${id}`), icon, plugin: true, place: { page: 'plugins', plugin: id } },
      ...(enabled ? settings : []).map((setting): Item => {
        const item = `${id}.${setting.key}`;
        // 1 つにまとめたもの（権限など）は、折りたたんであれば、まとめた行を見せる
        const group = setting_groups.find(({ keys }) => keys.includes(setting.key));
        const items = [item, ...(group ? [`${id}.${group.id}`] : [])];
        // 子ページがあるものも、プロジェクトごとの設定では通常の行になる
        const place: Place = scope !== null && setting.project
          ? { page: 'plugins', project: scope, items }
          : { page: 'plugins', plugin: id, ...(setting.page ? { subpage: setting.page } : { items }) };
        return { id: `plugin-setting:${item}`, label: setting.title, detail: name, words: wordsOf(`plugins.${item}`), icon, plugin: true, place };
      }),
    ];
  });
  return [...standard, ...own];
}

/** ショートカットの表と同じ文で探す。操作の名前と見出しは、今の言語で引き直す。 */
export function shortcutItems(format: Format, shortcuts: Shortcut[]): Item[] {
  const t = format as Translate;
  return shortcuts.map(({ id, group, title }) => {
    const item = `shortcuts.${id}`;
    const detail = t('settings-place', { page: t(PAGES.shortcuts.label), part: textOf(format, group) });
    return { id: item, label: textOf(format, title), detail, words: id.replaceAll('-', ' '), icon: 'keyboard', place: { page: 'shortcuts', items: [item] } };
  });
}

/** 探す画面に出す、設定の項目。show は、設定の画面を開いて、その項目を見せる。テーマは、探す画面の中で変えられる。 */
export function settingItems({ format, plugins, settings, workspace }: AppContext, show: (place: Place) => void): Source {
  const t = format as Translate;
  function themes(): Found[] {
    const { options, now } = themeChoices(t, settings.config, plugins.all);
    return options.map(({ value, label }) => ({ id: value, label, icon: value === now ? 'check' : 'eye', run: () => settings.set('appearance', themeChange(value)) }));
  }
  return {
    id: 'setting',
    title: () => t('palette-settings'),
    load: () => [
      { id: 'theme', label: t('palette-theme'), words: wordsOf('change theme', t('settings-theme-words')), icon: 'eye', next: themes },
      ...itemsOf(t, plugins.all, workspace.project).map(({ place, plugin, detail, ...item }): Found => ({
        ...item,
        badge: plugin ? t('palette-plugin') : undefined,
        // バッジと同じことは、2 度書かない
        detail: detail === t(PAGES.plugins.label) && plugin ? undefined : detail,
        run: () => show(place),
      })),
    ],
  };
}
