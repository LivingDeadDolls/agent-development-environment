import { invoke } from '@tauri-apps/api/core';
import type { ConfigPort } from '../../ports/config.ts';

export const tauriConfig: ConfigPort = {
  load: () => invoke('load_config'),
  save: (config) => invoke('save_config', { config }),
  open: () => invoke('open_config'),
};
