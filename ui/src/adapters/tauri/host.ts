import { invoke } from '@tauri-apps/api/core';
import type { HostPort } from '../../ports/host.ts';

export const tauriHost: HostPort = {
  messageLayers: () => invoke('message_layers'),
};
