import { invoke } from '@tauri-apps/api/core';
import type { WorkspacePort } from '../../ports/workspace.ts';

export const tauriWorkspace: WorkspacePort = {
  board: () => invoke('board'),
  addProject: () => invoke('add_project'),
  moveProject: (project, index) => invoke('move_project', { project, index }),
  renameProject: (project, name) => invoke('rename_project', { project, name }),
  chooseProjectIcon: (project) => invoke('choose_project_icon', { project }),
  resetProjectIcon: (project) => invoke('reset_project_icon', { project }),
  projectImage: (project) => invoke('project_image', { project }),
  canHaveWorktrees: (project) => invoke('can_have_worktrees', { project }),
  branches: (project) => invoke('project_branches', { project }),
  addTask: (project, title, plan) => invoke('add_task', { project, title, plan }),
  resumeTask: (task, skip) => invoke('resume_task', { task, skip }),
  renameTask: (task, title) => invoke('rename_task', { task, title }),
  changeTasks: (tasks, change) => invoke('change_tasks', { tasks, change }),
  moveTasks: (tasks, before) => invoke('move_tasks', { tasks, before }),
  stopTasks: (tasks) => invoke('stop_tasks', { tasks }),
  groupProject: (project, group) => invoke('group_project', { project, group }),
  taskBranches: () => invoke('task_branches'),
  ports: () => invoke('ports'),
  stopPort: (pid, port) => invoke('stop_port', { pid, port }),
  view: () => invoke('view'),
  saveView: (view) => invoke('save_view', { view }),
  openTask: (task) => invoke('open_task', { task }),
  removeTask: (task, keep) => invoke('remove_task', { task, keep }),
  removeProject: (project) => invoke('remove_project', { project }),
};
