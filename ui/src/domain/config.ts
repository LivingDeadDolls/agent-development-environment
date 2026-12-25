import type { Message } from './translate.ts';

/** 設定。項目の説明と既定の値は crates/config/src/model.rs。 */
export interface Config {
  general: GeneralConfig;
  appearance: AppearanceConfig;
  terminal: TerminalConfig;
  editor: EditorConfig;
  files: FilesConfig;
  tasks: TasksConfig;
  notifications: NotificationsConfig;
  browser: BrowserConfig;
  chat: ChatConfig;
  worktree: WorktreeConfig;
  changes: ChangesConfig;
  /** 利用者が作った配色。light_theme か dark_theme に書く名前 → 中身 */
  themes: Record<string, CustomTheme>;
  /** よく使うコマンド（名前 → 中身）。全体のもの。変えるのは QuickPort */
  commands: Record<string, QuickConfig>;
  /** 標準から変えたショートカット。読むのも変えるのも ConfigPort.shortcuts で、ここでは使わない */
  shortcuts: object;
  /** 有効にしたプラグイン（有効にした順）。項目の値は、読むのも変えるのも PluginPort */
  plugins: { enabled: string[] };
  /** 見つけたエージェントのうち、オフにしたもの。変えるのは PluginPort で、ここでは使わない */
  agents: object;
  /** プロジェクトごとの設定（フォルダの絶対パス → 値）。base は、変更を比べる起点のブランチ、format は、保存したときに整える道具（1 行に 1 つの「対象: コマンド」）、commands は、そのプロジェクトだけの、よく使うコマンド。プラグインの設定もあるが、ここでは使わない */
  projects: Record<string, { base?: string; message_note?: string; format?: string; commands: Record<string, QuickConfig>; worktree: Partial<WorktreeConfig>; browser: { profile?: string; automation?: boolean } }>;
}

export interface WorktreeConfig {
  create: boolean;
  base: string;
  place: string;
  prefix: string;
  /** 0 なら、自動では消さない */
  tidy_days: number;
}

/** プロジェクトの環境変数 1 つ。run なら、value は、値を出すコマンド。 */
export interface Variable {
  name: string;
  value: string;
  run: boolean;
}

/** path のプロジェクトでの、worktree の作り方。 */
export const worktreeIn = ({ worktree, projects }: Config, path: string): WorktreeConfig => ({ ...worktree, ...projects[path]?.worktree });

/** 標準の設定のうち、変える項目だけ。配色は、null にすると消える。 */
export type ConfigChange = { [S in 'general' | 'appearance' | 'terminal' | 'editor' | 'files' | 'tasks' | 'browser' | 'chat' | 'notifications' | 'worktree' | 'changes']?: Partial<Config[S]> } & { themes?: Record<string, CustomTheme | null> };

/** 設定に書いてある、よく使うコマンド。to は、空なら無い */
interface QuickConfig {
  run: string;
  to?: string;
}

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
  /** ⌘Q は、続けて 2 回で終わる */
  quit_twice: boolean;
  /** 初めての案内を、まだ出していない */
  welcome: boolean;
}

export interface TasksConfig {
  states: string[];
  archive_after: number;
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

export interface ChatConfig {
  /** 作業の途中で送った指示の扱い。queue は、終わるまで待つ。steer は、途中でもすぐに渡す */
  follow_up: 'queue' | 'steer';
  /** 契約の枠を使い切ったら、戻ってから自動で続ける */
  continue_after_limit: boolean;
  /** アプリを終えて途中で止まった作業を、開き直したときに自動で続ける */
  continue_after_restart: boolean;
  /** 作業が終わると、次の指示の候補を出す */
  suggest: boolean;
}

export interface EditorConfig {
  /** Markdown の、初めの見せ方（view.ts の Mode） */
  markdown: 'rich' | 'source' | 'both' | 'view';
  autosave: boolean;
  autosave_delay: number;
  wrap: boolean;
  whitespace: boolean;
  /** 保存するとき、最後が改行でなければ足す */
  final_newline: boolean;
  minimap: boolean;
  vim: boolean;
  font: string;
  font_size: number;
}

/** ファイルの一覧に、. で始まるもの（hidden）と、git が無視しているもの（ignored）も出すか */
export interface FilesConfig {
  hidden: boolean;
  ignored: boolean;
}

/** 変更の一覧と、差分の見せ方と、文を書いてもらうこと */
export interface ChangesConfig {
  tree: boolean;
  split: boolean;
  wrap: boolean;
  spaces: boolean;
  /** テストのファイルも見せる */
  tests: boolean;
  /** 差分の横に、変わったファイルの木を出す */
  files: boolean;
  colors: 'green-red' | 'blue-orange';
  /** ソース管理を見ている間、リモートの新しいものを、ときどき取ってくる */
  fetch: boolean;
  /** 文を書くプラグイン。空なら、先に有効にしたもの */
  writer: string;
  message_style: 'recent' | 'conventional' | 'plain';
  message_note: string;
}

export interface TerminalConfig {
  shell: string;
  shell_args: string[];
  restore_screen: boolean;
  font: string;
  font_size: number;
  font_weight: number;
  bold_weight: number;
  ligatures: boolean;
  line_height: number;
  padding: number;
  cursor: 'block' | 'bar' | 'underline';
  cursor_blink: boolean;
  /** 文字と背景の、色の差の下限。0 は自動、1 は変えない */
  contrast: number;
  bright_bold: boolean;
  scrollback: number;
  scroll_speed: number;
  scroll_fast: number;
  scroll_programs: number;
  scroll_on_input: boolean;
  shift_enter_newline: boolean;
  option_as_alt: boolean;
  yen_as_backslash: boolean;
  word_separators: string;
  hide_pointer: boolean;
  copy_on_select: boolean;
  paste_on_right_click: boolean;
  paste_on_middle_click: boolean;
  trim_indent_on_copy: boolean;
  program_can_copy: boolean;
  images: boolean;
}

/** ほかのターミナルの設定から取り込めるもの 1 つ。themes. で始まるものの値は、CustomTheme */
export interface Importable {
  app: string;
  title: string;
  key: string;
  value: unknown;
}

/** 起動したときの設定。ファイルを読めなければ、既定の値と、その理由。 */
export interface LoadedConfig {
  config: Config;
  /** 標準の値 */
  usual: Config;
  error: Message | null;
}
