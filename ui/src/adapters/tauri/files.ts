import { Channel, invoke } from '@tauri-apps/api/core';
import type { FilesPort } from '../../ports/files.ts';
import { nextTurn } from './turn.ts';

export const tauriFiles: FilesPort = {
  folder: (task) => invoke('work_folder', { task }),
  list: (task, folders) => invoke('list_files', { task, folders }),
  marks: (task) => invoke('file_marks', { task }),
  watch(task, act) {
    const changed = new Channel<string[] | null>();
    changed.onmessage = act;
    const id = nextTurn();
    void invoke('watch_files', { id, task, changed });
    return () => {
      changed.onmessage = () => {};
      void invoke('unwatch_files', { id });
    };
  },
  openOutside: (task, path) => invoke('open_file', { task, path }),
  reveal: (task, path) => invoke('reveal_file', { task, path }),
};
