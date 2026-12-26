import type { Message } from './translate.ts';

/** 設定。項目の説明と既定の値は crates/config/src/model.rs。 */
export interface Config {
  general: GeneralConfig;
  appearance: AppearanceConfig;
  terminal: TerminalConfig;
  editor: EditorConfig;
  files: FilesConfig;
  notifications: NotificationsConfig;
  browser: BrowserConfig;
  changes: ChangesConfig;
  /** どのプロジェクトでも同じもの。folder は、worktree を作る場所（空なら、リポジトリの隣）で、naming と branch_naming は、名前を生成するときに従う決まり */
  worktree: { folder: string; naming: string; branch_naming: string };
  /** 利用者が作った配色。light_theme か dark_theme に書く名前 → 中身 */
  themes: Record<string, CustomTheme>;
  /** 標準から変えたショートカット。読むのも変えるのも ConfigPort.shortcuts で、ここでは使わない */
  shortcuts: object;
  /** プラグインの設定。読むのも変えるのも PluginPort で、ここでは使わない */
  plugins: object;
  /** プロジェクトごとの設定（フォルダの絶対パス → 決めたものだけ）。base は、起点のブランチ */
  projects: Record<string, { worktree?: Partial<WorktreeConfig>; base?: string; browser?: { profile?: string; automation?: boolean } }>;
}

/** タスクの worktree を作る場所（空なら、全体のもの）と、作ったときと消す前に動かすもの。 */
export interface WorktreeConfig {
  folder: string;
  naming: string;
  branch_naming: string;
  setup: string;
  run: 'auto' | 'ask' | 'never';
  cleanup: string;
}

/** 標準の設定のうち、変える項目だけ。配色は、null にすると消える。 */
export type ConfigChange = { [S in 'general' | 'appearance' | 'terminal' | 'editor' | 'files' | 'browser' | 'notifications' | 'changes' | 'worktree']?: Partial<Config[S]> } & { themes?: Record<string, CustomTheme | null> };

export interface CustomTheme {
  title: string;
  /** ライトとダークの、どちらのときに使うものか */
  base: 'light' | 'dark';
  /** 色の名前 → #rrggbb。書いていない色は、標準のまま */
  colors: Record<string, string>;
}

export interface GeneralConfig {
  /** system は、macOS に合わせる */
  language: 'system' | 'ja' | 'en';
  confirm_close: boolean;
  check_updates: boolean;
  /** ターミナルに出たファイルを開くエディター。空なら、アプリの中。default なら、既定のアプリ */
  editor: string;
}

export interface AppearanceConfig {
  theme: 'system' | 'light' | 'dark';
  light_theme: string;
  dark_theme: string;
  background_image: string;
  background_strength: number;
  transparency: number;
  zoom: number;
  animation: boolean;
  dim_unused: boolean;
  tab_names: boolean;
  status_marks: 'dot' | 'symbol';
}

export interface NotificationsConfig {
  blocked: boolean;
  done: boolean;
  error: boolean;
  active: 'app' | 'system' | 'both' | 'off';
  inactive: 'system' | 'off';
  sound: boolean;
  content: boolean;
  badge: boolean;
}

export interface EditorConfig {
  autosave: boolean;
  autosave_delay: number;
  wrap: boolean;
  whitespace: boolean;
  font: string;
  font_size: number;
}

/** ファイルの一覧に、. で始まるもの（hidden）と、git が無視しているもの（ignored）も出すか */
export interface FilesConfig {
  hidden: boolean;
  ignored: boolean;
}

export interface BrowserConfig {
  /** 検索サービスの URL。%s に、言葉が入る */
  search: string;
  home: string;
  /** リンクを開く所。既定のブラウザーか、アプリの中の新しいタブか、横に分けた所 */
  links: 'outside' | 'tab' | 'split';
  link_menu: boolean;
  link_preview: boolean;
  automation: boolean;
  zoom: number;
  /** 新しいタブで使うもの。空なら、標準 */
  profile: string;
  /** ID → 名前 */
  profiles: Record<string, string>;
}

/** 変更の一覧と、差分の見せ方 */
export interface ChangesConfig {
  tree: boolean;
  split: boolean;
  wrap: boolean;
  spaces: boolean;
  /** 起点のブランチ。空か、そのプロジェクトに無ければ、デフォルトのブランチ */
  base: string;
}

export interface TerminalConfig {
  shell: string;
  font: string;
  font_size: number;
  line_height: number;
  padding: number;
  cursor: 'block' | 'bar' | 'underline';
  cursor_blink: boolean;
  scrollback: number;
  shift_enter_newline: boolean;
  option_as_alt: boolean;
  yen_as_backslash: boolean;
  copy_on_select: boolean;
  paste_on_right_click: boolean;
  paste_on_middle_click: boolean;
  trim_indent_on_copy: boolean;
  program_can_copy: boolean;
}

/** 起動したときの設定。ファイルを読めなければ、既定の値と、その理由。 */
export interface LoadedConfig {
  config: Config;
  error: Message | null;
}
