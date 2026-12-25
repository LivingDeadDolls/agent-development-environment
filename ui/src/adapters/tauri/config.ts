import { invoke } from '@tauri-apps/api/core';
import type { ConfigPort, EnvironmentPort } from '../../ports/config.ts';

export const tauriEnvironment: EnvironmentPort = {
  list: (project) => invoke('run_command', { id: 'env.list', args: { project } }),
  set: (project, variable) => invoke('run_command', { id: 'env.set', args: { project, ...variable } }),
  remove: (project, name) => invoke('run_command', { id: 'env.remove', args: { project, name } }),
  take: (project, text) => invoke('run_command', { id: 'env.import', args: { project, text } }),
  check: (project, name) => invoke('run_command', { id: 'env.check', args: { project, name } }),
};

export const tauriConfig: ConfigPort = {
  load: () => invoke('load_config'),
  change: (change) => invoke('change_config', { change }),
  setOwn: (project, key, value) => invoke('run_command', { id: value === null ? 'config.reset' : 'config.set', args: { key, project, ...(value !== null && { value }) } }),
  shortcuts: () => invoke('shortcuts'),
  setShortcut: (id, keys) => invoke('run_command', { id: 'config.set', args: { key: `shortcuts.${id}`, value: keys } }),
  chooseBackground: () => invoke('choose_background'),
  background: () => invoke('background'),
  importable: () => invoke('run_command', { id: 'config.importable', args: {} }),
  import: (app) => invoke('run_command', { id: 'config.import', args: { app } }),
  open: () => invoke('open_config'),
};
