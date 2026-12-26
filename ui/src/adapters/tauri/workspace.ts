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
  defaultBase: (project) => invoke('default_base', { project }),
  homeTask: (project) => invoke('home_task', { project }),
  fetchBranches: (project) => invoke('fetch_branches', { project }),
  prepareWorktree: (project, base) => invoke('prepare_worktree', { project, base }),
  addTask: (project, title, plan) => invoke('add_task', { project, title, plan }),
  resumeTask: (task, skip) => invoke('resume_task', { task, skip }),
  renameTask: (task, title) => invoke('rename_task', { task, title }),
  changeTasks: (tasks, change) => invoke('change_tasks', { tasks, change }),
  moveTasks: (tasks, before) => invoke('move_tasks', { tasks, before }),
  view: () => invoke('view'),
  saveView: (view) => invoke('save_view', { view }),
  openTask: (task) => invoke('open_task', { task }),
  removeTask: (task, keep, cleanup) => invoke('remove_task', { task, keep, cleanup }),
  removeProject: (project) => invoke('remove_project', { project }),
};
