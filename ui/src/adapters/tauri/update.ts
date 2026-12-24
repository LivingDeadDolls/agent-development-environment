import { Channel, invoke } from '@tauri-apps/api/core';
import type { UpdatePort } from '../../ports/update.ts';

export const tauriUpdate: UpdatePort = {
  possible: () => invoke('can_update'),
  check: () => invoke('check_update'),
  install: (act) => invoke('install_update', { progress: new Channel<number>(act) }),
  cancel: () => void invoke('cancel_update'),
};
