import { pageUrl, type PageAction, type PageRow, type Plugin, type PluginChoice, type PluginCommand, type PluginSetting } from '../domain/plugin.ts';
import type { PluginPort } from '../ports/plugins.ts';

/** メニューに並べるコマンド 1 つ。 */
interface Opener {
  plugin: string;
  command: string;
  title: string;
  icon: string | null;
  /** 横に並べて選んでもらうもの。選ばずに動かすなら null */
  picks: PluginChoice[] | null;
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
  /** メニューで選んでもらうもの（<プラグイン>.<設定> → 選択肢）。メニューを開いてすぐ出せるように、先に聞いておく */
  #picks = $state.raw<Record<string, PluginChoice[]>>({});
  #asked = 0;
  #project: number | null = null;
  #asking: Promise<void> | null = null;
  /** 最後に聞いた、設定の子ページの行（<プラグイン>.<ページ> → 行）。次に開いたとき、聞き終わるまで出しておく */
  #rows = $state.raw<Record<string, PageRow[]>>({});
  readonly #turns: Record<string, number> = {};
  /** 子ページで待っている操作の文。設定を閉じても続くので、画面ではなくここに持つ */
  #waiting = $state.raw<Record<string, string | undefined>>({});
  readonly port: PluginPort;

  constructor(port: PluginPort) {
    this.port = port;
  }

  async load(): Promise<void> {
    this.all = await this.port.list(null);
  }

  /** メニューで選んでもらうものを、聞き直す。今の値は、プロジェクトで変わる */
  askPicks(project: number | null): Promise<void> {
    this.#project = project;
    this.#asked++;
    // 調べるのに時間がかかるので、重ねて聞かない。聞いている間に頼まれたら、終わってからもう 1 回聞く
    return (this.#asking ??= this.#askPicks().finally(() => (this.#asking = null)));
  }

  async #askPicks(): Promise<void> {
    const [turn, project] = [this.#asked, this.#project];
    const wanted = this.#usable.flatMap(({ id, commands }) => commands.flatMap(({ choices }) => (choices === null ? [] : [[id, choices] as const])));
    const found = await Promise.all(wanted.map(async ([id, key]) => [`${id}.${key}`, await this.port.choices(id, key, project).catch(() => this.#picks[`${id}.${key}`] ?? [])] as const));
    if (turn !== this.#asked) return this.#askPicks();
    this.#picks = Object.fromEntries(found);
  }

  rowsOf = (plugin: string, page: string): PageRow[] | undefined => this.#rows[`${plugin}.${page}`];
  waitingFor = (plugin: string, page: string): string | undefined => this.#waiting[`${plugin}.${page}`];

  /** 子ページの行を聞き直す */
  async askRows(plugin: string, page: string): Promise<void> {
    const name = `${plugin}.${page}`;
    const turn = (this.#turns[name] = (this.#turns[name] ?? 0) + 1);
    const rows = await this.port.rows(plugin, page);
    // 先に聞いたものが、後から届くことがある
    if (turn === this.#turns[name]) this.#rows = { ...this.#rows, [name]: rows };
  }

  /** 子ページの操作をする。変わった設定は、core からの知らせで読み直される */
  async actOnPage(plugin: string, page: string, { id, waiting }: PageAction, row?: string, text?: string): Promise<void> {
    const name = `${plugin}.${page}`;
    if (waiting) this.#waiting = { ...this.#waiting, [name]: waiting };
    try {
      await this.port.act(plugin, page, id, row, text);
    } finally {
      if (waiting) this.#waiting = { ...this.#waiting, [name]: undefined };
    }
  }

  /** 子ページの行を、index 番目（自分を除いた並びでの番号）に動かす。保存を待たずに、先に並びを見せる */
  async moveRow(plugin: string, page: string, action: PageAction, row: PageRow, index: number): Promise<void> {
    const name = `${plugin}.${page}`;
    const rows = this.#rows[name] ?? [];
    if (rows.indexOf(row) === index) return;
    // 聞いている途中の、動かす前の並びを、後から出さない
    this.#turns[name] = (this.#turns[name] ?? 0) + 1;
    this.#rows = { ...this.#rows, [name]: rows.filter((one) => one !== row).toSpliced(index, 0, row) };
    try {
      await this.port.act(plugin, page, action.id, row.value, String(index + 1));
    } catch (e) {
      this.#rows = { ...this.#rows, [name]: rows };
      throw e;
    }
  }

  #listed = (plugins: Plugin[], place: PluginCommand['menu']): Opener[] =>
    plugins
      .flatMap(({ id, icon, commands }) =>
        commands.filter(({ menu }) => menu === place).map((command) => ({ plugin: id, command: command.id, title: command.title, icon, picks: command.choices === null ? null : (this.#picks[`${id}.${command.choices}`] ?? []) })),
      )
      // 選べるものが 1 つだけなら、選んでもらう意味が無い
      .filter(({ picks }) => !picks || picks.length > 1);

  get #usable(): Plugin[] {
    return this.all.filter(({ enabled, problem }) => enabled && !problem);
  }

  /** 有効なプラグインのページ。 */
  get pages(): OpenPage[] {
    return this.#usable.flatMap(({ id: plugin, icon, pages }) => pages.map(({ id, title, file, menu }) => ({ kind: `${plugin}.${id}`, title, icon, url: pageUrl(plugin, file), menu })));
  }

  /** そのコマンドが動いているタブを受け持つもの。 */
  #of = (command: string | null): Plugin[] => this.#usable.filter(({ programs }) => command !== null && programs.includes(command));

  /** そのコマンドがエージェントなら、その名前。 */
  agentName = (command: string | null): string | null => (this.isAgent(command) ? (this.#of(command)[0]?.name ?? null) : null);

  /** そのコマンドが動いているタブに出すアイコン。 */
  iconOf = (command: string | null): string | null => this.#of(command)[0]?.icon ?? null;

  /** 指示を渡して始められる、エージェント。新しいタスクで、一緒に始めるものとして選べる。command は、頼むときの名前（`claude.start`）。options は、そこで選べる設定。 */
  get starters(): { plugin: string; command: string; title: string; icon: string | null; options: PluginSetting[] }[] {
    return this.#usable.flatMap(({ id: plugin, icon, commands, settings }) =>
      commands.filter(({ prompt }) => prompt).map(({ id, title, options }) => ({ plugin, command: `${plugin}.${id}`, title, icon, options: options.flatMap((key) => settings.find((setting) => setting.key === key) ?? []) })),
    );
  }

  /** 新しいタスクに、ほかのサービスのものを取り込めるもの。 */
  get importers(): { plugin: string; title: string; icon: string | null }[] {
    return this.#usable.flatMap(({ id: plugin, icon, import: title }) => (title ? [{ plugin, title, icon }] : []));
  }

  /** 指示を打ち込める、エージェントのコマンドか。 */
  isAgent = (command: string | null): boolean => this.#of(command).some(({ commands }) => commands.some(({ prompt }) => prompt));

  /** 「+」の隣に並べるコマンド。 */
  get openers(): Opener[] {
    return this.#listed(this.#usable, 'tab-new');
  }

  /** そのコマンドが動いているタブの、右クリックのメニューに並べるコマンド。 */
  actionsOf = (command: string | null): Opener[] => this.#listed(this.#of(command), 'tab');
}
