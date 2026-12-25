import { invoke } from '@tauri-apps/api/core';
import type { ConfigPort } from '../../ports/config.ts';

export const tauriConfig: ConfigPort = {
  load: () => invoke('load_config'),
  change: (change) => invoke('change_config', { change }),
  setWorktree: (project, item, value) => invoke('run_command', { id: 'config.set', args: { key: `worktree.${item}`, value, project } }),
  chooseBackground: () => invoke('choose_background'),
  background: () => invoke('background'),
  open: () => invoke('open_config'),
};
