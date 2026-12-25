import { Channel, invoke } from '@tauri-apps/api/core';
import type { ProjectsPort } from '../../ports/projects.ts';

export const tauriProjects: ProjectsPort = {
  choose: () => invoke('choose_folder'),
  add: (folder) => invoke('add_folder', { folder }),
  inside: (folder) => invoke('find_repositories', { folder }),
  usualPlace: () => invoke('usual_place'),
  create: (parent, name, repository) => invoke('create_project', { parent, name, repository }),
  target: (url, parent, name) => invoke('clone_target', { url, parent, name }),
  clone(id, url, folder, tell) {
    const progress = new Channel<number>();
    progress.onmessage = tell;
    return invoke('clone_project', { id, url, folder, progress });
  },
  cancel: (id) => invoke('cancel_clone', { id }),
};
