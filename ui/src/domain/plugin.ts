/** 置いてあるプラグイン。形は、CLI の plugin.list と同じ（crates/app-core/src/commands/plugins.rs）。 */
export interface Plugin {
  id: string;
  /** 画像の URL */
  icon: string | null;
  /** アプリに組み込みのもの */
  builtin: boolean;
  name: string;
  /** 宣言に無ければ空 */
  version: string;
  author: string;
  detail: string;
  enabled: boolean;
  /** 宣言を読めない理由（プラグインを書く人向けの説明） */
  problem: string | null;
  /** このコマンドが動いているタブに、アイコンを出す */
  programs: string[];
  /** 新しいタスクに、ほかのサービスのもの（Issue など）を取り込むボタンの名前。無ければ null */
  import: string | null;
  commands: PluginCommand[];
  /** 自動で動かす出来事の名前 */
  events: string[];
  settings: PluginSetting[];
  setting_groups: SettingGroup[];
  setting_pages: SettingPage[];
  themes: PluginTheme[];
  /** 配色だけを提供するので、有効にしなくても使える */
  themes_only: boolean;
  pages: PluginPage[];
}

/** 新しいタスクに取り込めるもの 1 つ */
export interface Importable {
  value: string;
  /** タスクの名前になる */
  title: string;
  /** 見分けるための、短い文字（#7 など） */
  label: string;
}

/** タブとして開く HTML のページ 1 つ */
export interface PluginPage {
  id: string;
  title: string;
  /** HTML のファイル（プラグインのフォルダから見たパス） */
  file: string;
  /** 画面で並べる所。panel は、右のサイドパネル */
  menu: 'tab-new' | 'panel' | null;
}

/** ページのオリジン。プラグインごとに違い、本体とも違う（apps/desktop/src/pages.rs が配る）。 */
export const pageOrigin = (plugin: string): string => `plugin://${plugin}`;
export const pageUrl = (plugin: string, file: string): string => `${pageOrigin(plugin)}/${file.replace(/^\.\//, '').split('/').map(encodeURIComponent).join('/')}`;

/** 配色 1 つ */
export interface PluginTheme {
  id: string;
  title: string;
  /** ライトとダークの、どちらのときに使うものか */
  base: 'light' | 'dark';
  /** 色の名前 → #rrggbb */
  colors: Record<string, string>;
}

export interface PluginCommand {
  id: string;
  title: string;
  /** 画面で並べる所（crates/plugin/src/lib.rs の Menu） */
  menu: 'tab-new' | 'tab' | null;
  /** メニューで、横に並べて選んでもらう設定の項目。選ばずに動かすなら null */
  choices: string | null;
  /** エージェントを始めるもので、1 つ目の引数に、初めの指示を渡せる */
  prompt: boolean;
  /** 新しいタスクの画面で、一緒に選べる設定（PluginSetting の key） */
  options: string[];
}

/** いくつかの設定を、決まった組み合わせから 1 つ選んで、まとめて変えるもの */
export interface SettingGroup {
  id: string;
  title: string;
  detail: string;
  /** まとめる設定（PluginSetting の key） */
  keys: string[];
  sets: { title: string; detail: string; values: Record<string, SettingValue> }[];
}

/** 設定の画面で、プラグインの中に開く子ページ 1 つ */
export interface SettingPage {
  id: string;
  title: string;
  /** 行の並びの見出し。無ければ空 */
  heading: string;
  /** ページを開く行に、行の数と一緒に出す絵の名前（components/icons.ts） */
  icon: string | null;
  actions: PageAction[];
}

/** 子ページでできること 1 つ */
export interface PageAction {
  id: string;
  title: string;
  /** 見出しの右の、絵だけのボタン・行の右のボタン・行の右の「⋯」のメニュー・行をドラッグで並べ替えたとき */
  place: 'heading' | 'row' | 'more' | 'drag';
  /** 絵の名前（components/icons.ts） */
  icon: string | null;
  /** 動かす前に打ってもらう文字の、見出し */
  input: string | null;
  /** 終わるまで長く待つものの、待っている間に出す文 */
  waiting: string | null;
}

/** 子ページの行 1 つ */
export interface PageRow {
  value: string;
  title: string;
  /** 短い文字。無ければ空 */
  label: string;
  detail: string;
  /** 今使っているもの */
  current: boolean;
  /** この行でできること（PageAction の id） */
  actions: string[];
  /** 下の段に並べる、割合の棒 */
  meters: Meter[];
}

/** 割合 1 つ */
export interface Meter {
  title: string;
  /** 0〜100 */
  ratio: number;
  text: string;
  tone: 'warning' | 'error' | null;
}

export type SettingValue = string | number | boolean;

/** 選択肢 1 つ */
export interface PluginChoice {
  value: string;
  title: string;
  /** 表示名の後ろに出す、短い文字 */
  label: string | null;
  /** 表示名の隣に円で出す割合 */
  meter: Meter | null;
  /** 今の値 */
  selected: boolean;
}

export interface PluginSetting {
  key: string;
  title: string;
  detail: string;
  /** 空でなければ、この中から選ぶ */
  choices: string[];
  /** 選択肢を、プラグインに聞ける（PluginPort.choices） */
  asks: boolean;
  /** 全体の値を変える子ページ（SettingPage の id）。あれば、欄を並べない */
  page: string | null;
  /** プロジェクトごとに変えられる */
  project: boolean;
  /** シェルで動かす文字（コマンドや引数）を打つもの */
  code: boolean;
  /** 全体の設定の値 */
  value: SettingValue;
  /** 聞いたプロジェクトだけの値。決めていなければ null */
  own: SettingValue | null;
}
