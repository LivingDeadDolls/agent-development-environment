import { Channel, invoke } from '@tauri-apps/api/core';
import type { FilesPort } from '../../ports/files.ts';

export const tauriFiles: FilesPort = {
  folder: (task) => invoke('work_folder', { task }),
  list: (task, folders) => invoke('list_files', { task, folders }),
  marks: (task) => invoke('file_marks', { task }),
  watch(task, act) {
    const changed = new Channel<string[] | null>();
    changed.onmessage = act;
    void invoke('watch_files', { task, changed });
    return () => {
      changed.onmessage = () => {};
      void invoke('unwatch_files', { watcher: changed.id });
    };
  },
  openOutside: (task, path) => invoke('open_file', { task, path }),
  reveal: (task, path) => invoke('reveal_file', { task, path }),
};
