import { Channel, invoke } from '@tauri-apps/api/core';
import type { Hits } from '../../domain/find.ts';
import type { FindPort } from '../../ports/find.ts';
import { nextTurn } from './turn.ts';

export const tauriFind: FindPort = {
  names: (task, query, fresh) => invoke('find_names', { task, query, fresh }),
  symbols: (task, query, fresh) => invoke('find_symbols', { task, query, fresh }),
  closeNames: () => void invoke('close_names'),
  contents(task, query, act) {
    const found = new Channel<Hits[]>();
    found.onmessage = act;
    return invoke('search_files', { id: nextTurn(), task, query, found });
  },
  stop: () => void invoke('stop_search'),
};
