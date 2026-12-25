import { invoke } from '@tauri-apps/api/core';
import type { ConfigPort } from '../../ports/config.ts';

export const tauriConfig: ConfigPort = {
  load: () => invoke('load_config'),
  change: (change) => invoke('change_config', { change }),
  setOwn: (project, key, value) => (value === null ? invoke('run_command', { id: 'config.reset', args: { key, project } }) : invoke('run_command', { id: 'config.set', args: { key, value, project } })),
  shortcuts: () => invoke('shortcuts'),
  setShortcut: (id, keys) => invoke('run_command', { id: 'config.set', args: { key: `shortcuts.${id}`, value: keys } }),
  chooseBackground: () => invoke('choose_background'),
  background: () => invoke('background'),
  open: () => invoke('open_config'),
};
