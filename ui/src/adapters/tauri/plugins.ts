import { invoke } from '@tauri-apps/api/core';
import type { PageRow, Plugin, PluginChoice } from '../../domain/plugin.ts';
import type { PluginPort } from '../../ports/plugins.ts';

/** CLI と同じ名前と引数で頼む（crates/app-core/src/commands.rs）。 */
const run = <T = void>(id: string, args: object) => invoke<T>('run_command', { id, args });

export const tauriPlugins: PluginPort = {
  list: (project) => run<Plugin[]>('plugin.list', { project, icons: true }),
  choices: (plugin, key, project, settings) => run<PluginChoice[]>('plugin.choices', { plugin, key, project, settings }),
  enable: (plugin, on) => run(on ? 'plugin.enable' : 'plugin.disable', { plugin }),
  set: (plugin, key, value, project) => run('config.set', { key: `plugins.${plugin}.${key}`, value, project }),
  reset: (plugin, key, project) => run('config.reset', { key: `plugins.${plugin}.${key}`, project }),
  setGroup: (plugin, group, set, project) => {
    // 宣言が変わったとき、同じ番号の別のセットを書かないよう、選んだ値を渡す
    const values = set === null ? Object.fromEntries(group.keys.map((key) => [key, null])) : group.sets[set].values;
    return invoke('set_plugin_group', { plugin, group: group.id, values, project });
  },
  rows: (plugin, page) => run<PageRow[]>('plugin.page', { plugin, page }),
  act: (plugin, page, action, row, text) => run('plugin.page', { plugin, page, action, row, text }),
  cancelOnPage: (plugin, page) => run('plugin.page', { plugin, page, action: 'cancel' }),
  namers: (project) => invoke('namers', { project }),
  generateNames: (project, plugin, title) => invoke('generate_names', { project, plugin, title }),
  importables: (project, plugin, words) => invoke('importables', { project, plugin, words }),
  linkImport: (task, plugin, { value, title }) => invoke('link_import', { task, plugin, value, title }),
  run: (plugin, command, task, args) => run(`${plugin}.${command}`, { task, args }),
  runFromPage: (plugin, command, task, args) => invoke('run_page_command', { plugin, command, task, args }),
  openFolder: (plugin) => invoke('open_plugins', { plugin }),
};
