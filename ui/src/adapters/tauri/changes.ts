import { invoke } from '@tauri-apps/api/core';
import type { ChangesPort } from '../../ports/changes.ts';

export const tauriChanges: ChangesPort = {
  inside: (task) => invoke('repositories_in', { task }),
  choose: (task, path) => invoke('choose_repository', { task, path }),
  read: (task) => invoke('changes', { task }),
  files: (task, scope) => invoke('changed_files', { task, scope }),
  patches: (task, from, to, all, spaces) => invoke('patches', { task, from, to, files: all.map(({ path, old, area }) => ({ path, old, fresh: area === 'untracked' })), spaces }),
  text: (task, at, path) => invoke('change_text', { task, at, path }),
  image: (task, at, path) => invoke('change_image', { task, at, path }),
  conflicts: (task, path) => invoke('conflicts', { task, path }),
  branches: (task) => invoke('branches', { task }),
  commits: (task, from, to) => invoke('commits', { task, from, to }),
  history: (task, all, most) => invoke('history', { task, all, most }),
  fetchBehind: (task) => invoke('fetch_behind', { task }),
  message: (task, commit) => invoke('commit_message', { task, commit }),
  discarded: (task) => invoke('discarded', { task }),
  act: (task, act) => invoke('change', { task, act }),
  write: (task) => invoke('write_message', { task }),
  branchName: (task, title) => invoke('free_branch', { task, title }),
  stop: (task) => invoke('stop_change', { task }),
  start: (task) => invoke('start_managing', { task }),
  show: (task, scope, path) => invoke('show_changes', { task, scope, path }),
  showHistory: (task) => invoke('show_history', { task }),
};
