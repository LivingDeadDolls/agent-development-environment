import { invoke } from '@tauri-apps/api/core';
import type { ConfigPort } from '../../ports/config.ts';

export const tauriConfig: ConfigPort = {
  load: () => invoke('load_config'),
  change: (change) => invoke('change_config', { change }),
  setWorktree: (project, item, value) => invoke('run_command', { id: 'config.set', args: { key: `worktree.${item}`, value, project } }),
  setOwn: (project, key, value) => invoke('run_command', { id: value === null ? 'config.reset' : 'config.set', args: { key, project, ...(value !== null && { value }) } }),
  shortcuts: () => invoke('shortcuts'),
  setShortcut: (id, keys) => invoke('run_command', { id: 'config.set', args: { key: `shortcuts.${id}`, value: keys } }),
  chooseBackground: () => invoke('choose_background'),
  background: () => invoke('background'),
  editors: () => invoke('editors'),
  open: () => invoke('open_config'),
};
