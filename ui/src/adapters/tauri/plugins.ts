import { invoke } from '@tauri-apps/api/core';
import type { Plugin, PluginCard, PluginChoice, PluginHit, PluginRow } from '../../domain/plugin.ts';
import type { PluginPort } from '../../ports/plugins.ts';

/** CLI と同じ名前と引数で頼む（crates/app-core/src/commands.rs）。 */
const run = <T = void>(id: string, args: object) => invoke<T>('run_command', { id, args });

export const tauriPlugins: PluginPort = {
  list: (project) => run<Plugin[]>('plugin.list', { project, icons: true }),
  choices: (plugin, key, project) => run<PluginChoice[]>('plugin.choices', { plugin, key, project }),
  enable: (plugin, on) => run(on ? 'plugin.enable' : 'plugin.disable', { plugin }),
  look: () => run('plugin.look', {}),
  set: (plugin, key, value, project) => run('config.set', { key: `plugins.${plugin}.${key}`, value, project }),
  reset: (plugin, key, project) => run('config.reset', { key: `plugins.${plugin}.${key}`, project }),
  run: (plugin, command, task, args) => run(`${plugin}.${command}`, { task, args }),
  runFromPage: (plugin, command, task, args) => invoke('run_page_command', { plugin, command, task, args }),
  write: (how) => run<string>('text.write', { how }),
  rows: (plugin, task) => run<PluginRow[]>('plugin.rows', { plugin, task }),
  cards: (plugin) => run<PluginCard[]>('plugin.cards', { plugin }),
  search: (plugin, query, at) => run<PluginHit[]>('plugin.search', { plugin, query, ...at }),
  openFolder: (plugin) => invoke('open_plugins', { plugin }),
};
