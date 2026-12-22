import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import type { HostPort, MenuCommand } from '../../ports/host.ts';

export const tauriHost: HostPort = {
  messageLayers: () => invoke('message_layers'),
  // 記録に失敗したことを記録しようとして、繰り返さないように
  logError: (message) => invoke<void>('log_error', { message }).catch(() => {}),
  onMenu(act) {
    const listening = listen<MenuCommand>('menu', ({ payload }) => act(payload));
    return () => void listening.then((stop) => stop());
  },
};
