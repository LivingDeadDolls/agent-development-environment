import { invoke } from '@tauri-apps/api/core';
import type { ConfigPort } from '../../ports/config.ts';

export const tauriConfig: ConfigPort = {
  load: () => invoke('load_config'),
  change: (change) => invoke('change_config', { change }),
  chooseBackground: () => invoke('choose_background'),
  background: () => invoke('background'),
  open: () => invoke('open_config'),
};
