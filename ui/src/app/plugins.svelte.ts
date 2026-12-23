import type { Plugin } from '../domain/plugin.ts';
import type { PluginPort } from '../ports/plugins.ts';

/** 置いてあるプラグイン。 */
export class Plugins {
  all = $state.raw<Plugin[]>([]);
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
