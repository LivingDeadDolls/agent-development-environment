import type { Plugin, PluginChoice } from '../domain/plugin.ts';
import type { PluginPort } from '../ports/plugins.ts';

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

  /** 「+」の隣に並べるコマンド。 */
  get openers(): { plugin: string; command: string; title: string; icon: string | null }[] {
    const usable = this.all.filter(({ enabled, problem }) => enabled && !problem);
    return usable.flatMap(({ id, icon, commands }) => commands.filter(({ menu }) => menu === 'tab-new').map((command) => ({ plugin: id, command: command.id, title: command.title, icon })));
  }
}
