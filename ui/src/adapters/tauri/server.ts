import { invoke } from '@tauri-apps/api/core';
import type { ServerPort } from '../../ports/server.ts';

const run = <T = void>(action: string, args: object = {}) => invoke<T>('run_command', { id: `port.${action}`, args });

export const tauriServers: ServerPort = {
  list: () => run('list', { all: true }),
  async open({ url }, task) {
    const tab = await invoke<string>('run_command', { id: 'browser.open', args: { task, url } });
    await invoke('run_command', { id: 'tab.focus', args: { tab } });
  },
  openOutside: ({ port, pid }) => run('open', { port, pid }),
  stop: ({ port, pid }) => run('stop', { port, pid, force: true }),
};
