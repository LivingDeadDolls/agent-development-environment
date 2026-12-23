import { invoke } from '@tauri-apps/api/core';
import type { LayoutPort } from '../../ports/layout.ts';

export const tauriLayout: LayoutPort = {
  layout: (task) => invoke('layout', { task }),
  addGroup: (task) => invoke('add_group', { task }),
  splitGroup: (task, group, side) => invoke('split_group', { task, group, side }),
  mergeGroup: (task, group, pane, side) => invoke('merge_group', { task, group, pane, side }),
  detachPane: (task, pane) => invoke('detach_pane', { task, pane }),
  closeGroup: (task, group) => invoke('close_group', { task, group }),
  closePane: (task, pane) => invoke('close_pane', { task, pane }),
  selectGroup: (task, group) => invoke('select_group', { task, group }),
  focusPane: (task, pane) => invoke('focus_pane', { task, pane }),
  moveGroup: (task, group, index) => invoke('move_group', { task, group, index }),
  equalizePanes: (task) => invoke('equalize_panes', { task }),
  resizeSplit: (task, split, ratio) => invoke('resize_split', { task, split, ratio }),
  running: () => invoke('running'),
  panesBusy: (task, panes) => invoke('panes_busy', { task, panes }),
  paneCommands: (task, panes) => invoke('pane_commands', { task, panes }),
};
