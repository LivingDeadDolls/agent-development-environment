import type { Config } from '../domain/config.ts';
import { pageUrl, type Plugin, type PluginChoice, type PluginCommand } from '../domain/plugin.ts';
import type { PluginPort } from '../ports/plugins.ts';

/** メニューに並べるコマンド 1 つ。 */
export interface Opener {
  plugin: string;
  command: string;
  title: string;
  icon: string | null;
  /** 横に並べて選んでもらうもの。選ばずに動かすなら null */
  picks: PluginChoice[] | null;
}

/** 新しいタスクで、一緒に始めるもの 1 つ。 */
interface Launcher {
  /** 頼むときの名前（crates/app-core/src/commands/plugins.rs の starter） */
  command: string;
  plugin: string;
  title: string;
  /** 画面のある会話 */
  chat: boolean;
  /** 初めの指示を渡せる */
  prompt: boolean;
  /** 始めるときに、選んで変えられる設定がある */
  optional: boolean;
}

/** 開けるページ 1 つ。 */
interface OpenPage {
  /** ペインの中身の種類としての名前（`<プラグイン>.<ページ>`） */
  kind: string;
  title: string;
  /** プラグインのアイコン */
  icon: string | null;
  url: string;
  menu: 'tab-new' | 'panel' | null;
}

/** 置いてあるプラグイン。 */
export class Plugins {
  all = $state.raw<Plugin[]>([]);
  /** 最後に聞いた選択肢（設定の名前 → 選択肢）。次に開いたとき、聞き終わるまで出しておく */
  readonly choices = $state<Record<string, PluginChoice[]>>({});
  /** メニューで選んでもらうもの（<プラグイン>.<設定> → 選択肢）。メニューを開いてから届くと、押す行がずれるので、先に聞いておく */
  #picks = $state.raw<Record<string, PluginChoice[]>>({});
  #asked = 0;
  readonly port: PluginPort;

  constructor(port: PluginPort) {
    this.port = port;
  }

  async load(): Promise<void> {
    this.all = await this.port.list(null);
  }

  /** メニューで選んでもらうものを、聞き直す。今の値は、プロジェクトで変わる */
  async askPicks(project: number | null): Promise<void> {
    const turn = ++this.#asked;
    const wanted = this.#usable.flatMap(({ id, commands }) => commands.flatMap(({ choices }) => (choices === null ? [] : [[id, choices] as const])));
    const found = await Promise.all(wanted.map(async ([id, key]) => [`${id}.${key}`, await this.port.choices(id, key, project).catch(() => [])] as const));
    // 先に聞いたものが、後から届くことがある
    if (turn === this.#asked) this.#picks = Object.fromEntries(found);
  }

  #listed = (plugins: Plugin[], ...places: PluginCommand['menu'][]): Opener[] =>
    plugins
      .flatMap(({ id, icon, commands }) =>
        commands.filter(({ menu }) => places.includes(menu)).map((command) => ({ plugin: id, command: command.id, title: command.title, icon, picks: command.choices === null ? null : (this.#picks[`${id}.${command.choices}`] ?? []) })),
      )
      // 選べるものが 1 つだけなら、選んでもらう意味が無い
      .filter(({ picks }) => !picks || picks.length > 1);

  get #usable(): Plugin[] {
    return this.all.filter(({ enabled, problem }) => enabled && !problem);
  }

  /** エージェントを動かすもの。まだ有効にしていないものも。 */
  get forAgents(): Plugin[] {
    return this.all.filter(({ agent, commands, problem }) => !problem && (agent || commands.some(({ starts }) => starts)));
  }

  /** 会話の相手にできるもの。 */
  get agents(): Pick<Plugin, 'id' | 'name' | 'icon'>[] {
    return this.#usable.filter(({ agent }) => agent);
  }

  /** 有効なプラグインのページ。 */
  get pages(): OpenPage[] {
    return this.#usable.flatMap(({ id: plugin, icon, pages }) => pages.map(({ id, title, file, menu }) => ({ kind: `${plugin}.${id}`, title, icon, url: pageUrl(plugin, file), menu })));
  }

  /** 打った言葉で探せるもの。 */
  get searchers(): Plugin[] {
    return this.#usable.filter(({ searches }) => searches);
  }

  /** サイドバーに行を出すもの。 */
  get sidebars(): Plugin[] {
    return this.#usable.filter(({ sidebar }) => sidebar);
  }

  /** タスクのカードに短い文字を足すもの。 */
  get carding(): Plugin[] {
    return this.#usable.filter(({ cards }) => cards);
  }

  /** そのコマンドが動いているタブを受け持つもの。 */
  #of = (command: string | null): Plugin[] => this.#usable.filter(({ programs }) => command !== null && programs.includes(command));

  /** そのコマンドが動いているタブに出すアイコン。 */
  iconOf = (command: string | null): string | null => this.#of(command)[0]?.icon ?? null;

  /** 指示を渡して始められる、エージェント。command は、頼むときの名前（`claude.start`）。 */
  get starters(): { plugin: string; command: string; title: string; icon: string | null }[] {
    return this.#usable.flatMap(({ id: plugin, icon, commands }) => commands.filter(({ prompt }) => prompt).map(({ id, title }) => ({ plugin, command: `${plugin}.${id}`, title, icon })));
  }

  /** 新しいタスクで、一緒に始めるものとして選べるもの。プラグインのコマンドと、画面のある会話。 */
  get launchers(): Launcher[] {
    const optional = (plugin: string) => this.#usable.some(({ id, settings }) => id === plugin && settings.some(({ choices, asks }) => choices.length > 0 || asks));
    const chats = this.agents.map(({ id, name }) => ({ command: `chat.${id}`, plugin: id, title: name, chat: true, prompt: true, optional: false }));
    const starts = this.#usable.flatMap(({ id: plugin, commands }) => commands.filter(({ starts }) => starts).map(({ id, title, prompt }) => ({ command: `${plugin}.${id}`, plugin, title, chat: false, prompt, optional: optional(plugin) })));
    return [...starts, ...chats];
  }

  /** 指示を打ち込める、エージェントのコマンドか。 */
  isAgent = (command: string | null): boolean => this.#of(command).some(({ commands }) => commands.some(({ starts }) => starts));

  /** 短い文を書けるもの。 */
  get writers(): Plugin[] {
    return this.#usable.filter(({ writes }) => writes);
  }

  /** 文を書くもの。設定で選んだものか、無ければ、先に有効にしたもの（crates/app-core/src/commands/plugins.rs の writer と同じ）。 */
  writer = ({ changes, plugins }: Config): Plugin | null => [changes.writer, ...plugins.enabled].map((id) => this.writers.find((one) => one.id === id)).find((one) => one) ?? null;

  /** 「ソース管理」のメニューに並べるコマンド。 */
  get changers(): Opener[] {
    return this.#listed(this.#usable, 'changes');
  }

  /** 「+」の隣に並べるコマンド。タスクのためのものも、開いているタスクのために並べる。 */
  get openers(): Opener[] {
    return this.#listed(this.#usable, 'tab-new', 'task');
  }

  /** サイドバーのタスクの、右クリックのメニューに並べるコマンド。 */
  get taskActions(): Opener[] {
    return this.#listed(this.#usable, 'task');
  }

  /** そのコマンドが動いているタブの、右クリックのメニューに並べるコマンド。 */
  actionsOf = (command: string | null): Opener[] => this.#listed(this.#of(command), 'tab');
}
