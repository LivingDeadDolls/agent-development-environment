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
  show: (task, path, place, preview) => invoke('show_file', { task, path, place, preview }),
  keep: (task, path) => invoke('keep_file', { task, path }),
  read: (task, path) => invoke('read_file', { task, path }),
  committed: (task, path) => invoke('committed_text', { task, path }),
  save: (task, path, text, format, base) => invoke('save_file', { task, path, text, format, base }),
  draftPaths: (task) => invoke('draft_paths', { task }),
  draft: (task, path) => invoke('draft', { task, path }),
  keepDraft: (task, path, draft) => invoke('keep_draft', { task, path, draft }),
  unsaved: (task, panes, dirty) => invoke('unsaved', { task, panes, dirty }),
  create: (task, path, folder) => invoke('create_file', { task, path, folder }),
  rename: (task, from, to) => invoke('rename_file', { task, from, to }),
  shift: (task, paths, folder) => invoke('shift_files', { task, paths, folder }),
  copy: (task, paths, folder) => invoke('copy_files', { task, paths, folder }),
  trash: (task, paths) => invoke('trash_files', { task, paths }),
  undo: (task) => invoke('undo_files', { task }),
  openOutside: (task, path) => invoke('open_file', { task, path }),
  reveal: (task, path) => invoke('reveal_file', { task, path }),
};
