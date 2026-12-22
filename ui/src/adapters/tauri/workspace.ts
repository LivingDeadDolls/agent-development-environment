import { invoke } from '@tauri-apps/api/core';
import type { WorkspacePort } from '../../ports/workspace.ts';

export const tauriWorkspace: WorkspacePort = {
  board: () => invoke('board'),
  addProject: () => invoke('add_project'),
  addTask: (project, title) => invoke('add_task', { project, title }),
};
