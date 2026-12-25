/** 置いてあるプラグイン。形は、CLI の plugin.list と同じ（crates/app-core/src/commands/plugins.rs）。 */
export interface Plugin {
  id: string;
  /** 1 つのプラグインが扱う、いくつものエージェントの 1 つなら、そのプラグイン */
  parent: string | null;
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
  /** 打った言葉で探せるものがある（PluginPort.search） */
  searches: boolean;
  /** 会話の相手になる */
  agent: boolean;
  /** いくつものエージェントを扱う。入っているものが、1 つずつ別のプラグインとして並ぶ（parent） */
  agents: boolean;
  /** 短い文（コミットメッセージなど）を書ける */
  writes: boolean;
  commands: PluginCommand[];
  /** 自動で動かす出来事の名前 */
  events: string[];
  settings: PluginSetting[];
  themes: PluginTheme[];
  pages: PluginPage[];
  /** サイドバーに行を出すもの。every は、聞き直す間隔（秒） */
  sidebar: { every: number } | null;
  /** タスクのカードに短い文字を足すもの */
  cards: { every: number } | null;
}

/** 目立たせ方 */
export type Tone = 'done' | 'warning' | 'error';

/** タスクのカードに足す短い文字 1 つ */
export interface PluginCard {
  task: number;
  text: string;
  /** 乗せたときに出す説明 */
  detail: string;
  tone: Tone | null;
  /** 押すと開くページ */
  url: string | null;
}

/** サイドバーの行 1 つ */
export interface PluginRow {
  title: string;
  value: string;
  /** 棒の長さ（0〜100）。無ければ、棒を出さない */
  ratio: number | null;
  /** 乗せたときに出す説明 */
  detail: string;
  tone: Tone | null;
  /** 棒に付ける目印の場所（0〜100） */
  mark: number | null;
  /** 押したときにすること。1 つなら、それが動く。いくつもあれば、メニューで選ぶ */
  items: PluginRowItem[];
}

/** 行を押したときにすること 1 つ */
export interface PluginRowItem {
  title: string;
  /** 今選んでいるもの */
  selected: boolean;
  /** 動かす、そのプラグインのコマンド */
  command: string;
  args: string[];
}

/** プラグインが探して見つけたもの 1 つ。選ぶと、そのプラグインのコマンドが動く */
export interface PluginHit {
  title: string;
  detail: string;
  command: string;
  args: string[];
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
  menu: 'tab-new' | 'tab' | 'task' | 'changes' | null;
  /** メニューで、横に並べて選んでもらう設定の項目。選ばずに動かすなら null */
  choices: string | null;
  /** エージェントを始めるもの */
  starts: boolean;
  /** エージェントを始めるもので、1 つ目の引数に、初めの指示を渡せる */
  prompt: boolean;
}

export type SettingValue = string | number | boolean;

/** 選択肢 1 つ */
export interface PluginChoice {
  value: string;
  title: string;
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
  /** プロジェクトごとに変えられる */
  project: boolean;
  /** 鍵やパスワード。値は届かず、保存してあるかだけが分かる（空でなければ、してある） */
  /** 鍵やパスワード。value は、置いてあるか */
  secret: boolean;
  /** 全体の設定の値 */
  value: SettingValue;
  /** 聞いたプロジェクトだけの値。決めていなければ null */
  own: SettingValue | null;
}
