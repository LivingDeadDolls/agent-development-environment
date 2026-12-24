import { invoke } from '@tauri-apps/api/core';
import type { ServerPort } from '../../ports/server.ts';

const run = <T = void>(action: string, args: object = {}) => invoke<T>('run_command', { id: `server.${action}`, args });

export const tauriServers: ServerPort = {
  list: () => run('list'),
  open: ({ port, pid }) => run('open', { port, pid }),
  stop: ({ port, pid }) => run('stop', { port, pid, force: true }),
};
