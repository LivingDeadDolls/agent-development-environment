import { pageUrl, type Plugin, type PluginChoice, type PluginCommand } from '../domain/plugin.ts';
import type { PluginPort } from '../ports/plugins.ts';

/** メニューに並べるコマンド 1 つ。 */
interface Opener {
  plugin: string;
  command: string;
  title: string;
  icon: string | null;
}

/** 開けるページ 1 つ。 */
interface OpenPage {
  /** ペインの中身の種類としての名前（`<プラグイン>.<ページ>`） */
  kind: string;
  title: string;
  /** プラグインのアイコン */
  icon: string | null;
  url: string;
  menu: 'tab-new' | null;
}

const listed = (plugins: Plugin[], place: PluginCommand['menu']): Opener[] =>
  plugins.flatMap(({ id, icon, commands }) => commands.filter(({ menu }) => menu === place).map((command) => ({ plugin: id, command: command.id, title: command.title, icon })));

/** 置いてあるプラグイン。 */
export class Plugins {
  all = $state.raw<Plugin[]>([]);
  /** 最後に聞いた選択肢（設定の名前 → 選択肢）。次に開いたとき、聞き終わるまで出しておく */
  readonly choices = $state<Record<string, PluginChoice[]>>({});
  readonly port: PluginPort;

  constructor(port: PluginPort) {
    this.port = port;
  }

  async load(): Promise<void> {
    this.all = await this.port.list(null);
  }

  get #usable(): Plugin[] {
    return this.all.filter(({ enabled, problem }) => enabled && !problem);
  }

  /** 会話の相手にできるもの。 */
  get agents(): Pick<Plugin, 'id' | 'name' | 'icon'>[] {
    return this.#usable.filter(({ agent }) => agent);
  }

  /** 有効なプラグインのページ。 */
  get pages(): OpenPage[] {
    return this.#usable.flatMap(({ id: plugin, icon, pages }) => pages.map(({ id, title, file, menu }) => ({ kind: `${plugin}.${id}`, title, icon, url: pageUrl(plugin, file), menu })));
  }

  /** そのコマンドが動いているタブを受け持つもの。 */
  #of = (command: string | null): Plugin[] => this.#usable.filter(({ programs }) => command !== null && programs.includes(command));

  /** そのコマンドが動いているタブに出すアイコン。 */
  iconOf = (command: string | null): string | null => this.#of(command)[0]?.icon ?? null;

  /** 「+」の隣に並べるコマンド。 */
  get openers(): Opener[] {
    return listed(this.#usable, 'tab-new');
  }

  /** そのコマンドが動いているタブの、右クリックのメニューに並べるコマンド。 */
  actionsOf = (command: string | null): Opener[] => listed(this.#of(command), 'tab');
}
