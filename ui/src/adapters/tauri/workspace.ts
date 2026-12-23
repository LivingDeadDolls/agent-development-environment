import { invoke } from '@tauri-apps/api/core';
import type { WorkspacePort } from '../../ports/workspace.ts';

export const tauriWorkspace: WorkspacePort = {
  board: () => invoke('board'),
  addProject: () => invoke('add_project'),
  moveProject: (project, index) => invoke('move_project', { project, index }),
  projectImage: (project) => invoke('project_image', { project }),
  addTask: (project, title) => invoke('add_task', { project, title }),
  renameTask: (task, title) => invoke('rename_task', { task, title }),
  openTask: (task) => invoke('open_task', { task }),
  removeTask: (task) => invoke('remove_task', { task }),
  removeProject: (project) => invoke('remove_project', { project }),
};
