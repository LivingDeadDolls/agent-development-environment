import { invoke } from '@tauri-apps/api/core';
import type { PageRow, Plugin, PluginChoice, PluginRow } from '../../domain/plugin.ts';
import type { PluginPort } from '../../ports/plugins.ts';

/** CLI と同じ名前と引数で頼む（crates/app-core/src/commands.rs）。 */
const run = <T = void>(id: string, args: object) => invoke<T>('run_command', { id, args });

export const tauriPlugins: PluginPort = {
  list: (project) => run<Plugin[]>('plugin.list', { project, icons: true }),
  choices: (plugin, key, project) => run<PluginChoice[]>('plugin.choices', { plugin, key, project }),
  enable: (plugin, on) => run(on ? 'plugin.enable' : 'plugin.disable', { plugin }),
  set: (plugin, key, value, project) => run('config.set', { key: `plugins.${plugin}.${key}`, value, project }),
  reset: (plugin, key, project) => run('config.reset', { key: `plugins.${plugin}.${key}`, project }),
  pageRows: (plugin, page) => run<PageRow[]>('plugin.page', { plugin, page }),
  act: (plugin, page, action, row, text) => run('plugin.page', { plugin, page, action, row, text }),
  cancelOnPage: (plugin, page) => run('plugin.page', { plugin, page, action: 'cancel' }),
  run: (plugin, command, task, args) => run(`${plugin}.${command}`, { task, args }),
  rows: (plugin, task) => run<PluginRow[]>('plugin.rows', { plugin, task }),
  openFolder: (plugin) => invoke('open_plugins', { plugin }),
};
