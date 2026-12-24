import { invoke } from '@tauri-apps/api/core';
import type { ConfigPort } from '../../ports/config.ts';

export const tauriConfig: ConfigPort = {
  load: () => invoke('load_config'),
  change: (change) => invoke('change_config', { change }),
  setOwn: (key, project, value) => invoke('run_command', { id: 'config.set', args: { key, project, value } }),
  shortcuts: () => invoke('shortcuts'),
  setShortcut: (id, keys) => invoke('run_command', { id: 'config.set', args: { key: `shortcuts.${id}`, value: keys } }),
  chooseBackground: () => invoke('choose_background'),
  background: () => invoke('background'),
  open: () => invoke('open_config'),
};
