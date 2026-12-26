import { invoke } from '@tauri-apps/api/core';
import type { LayoutPort } from '../../ports/layout.ts';

export const tauriLayout: LayoutPort = {
  layout: (task) => invoke('layout', { task }),
  addGroup: (task, content) => invoke('add_group', { task, content }),
  splitPane: (task, pane, side, content) => invoke('split_pane', { task, pane, side, content }),
  mergeGroup: (task, group, pane, side) => invoke('merge_group', { task, group, pane, side }),
  placePane: (task, pane, side) => invoke('place_pane', { task, pane, side }),
  placePaneBeside: (task, pane, to, side) => invoke('place_pane_beside', { task, pane, to, side }),
  movePane: (task, pane, index) => invoke('move_pane', { task, pane, index }),
  detachPane: (task, pane) => invoke('detach_pane', { task, pane }),
  closePane: (task, pane) => invoke('close_pane', { task, pane }),
  focusPane: (task, pane) => invoke('focus_pane', { task, pane }),
  moveGroup: (task, group, index) => invoke('move_group', { task, group, index }),
  equalizePanes: (task) => invoke('equalize_panes', { task }),
  resizeSplit: (task, split, ratio) => invoke('resize_split', { task, split, ratio }),
  panel: () => invoke('panel'),
  setPanel: (panel) => invoke('set_panel', { panel }),
  setPaneData: (task, pane, data) => invoke('set_pane_data', { task, pane, data }),
  renamePane: (task, pane, title) => invoke('rename_pane', { task, pane, title }),
  paneFolder: (task, pane) => invoke('pane_folder', { task, pane }),
  paneStarted: (task, pane) => invoke('pane_started', { task, pane }),
  running: () => invoke('running'),
  tabs: () => invoke('tabs'),
  panesBusy: (task, panes) => invoke('panes_busy', { task, panes }),
  paneFronts: (task, panes, seen) => invoke('pane_fronts', { task, panes, seen }),
  active: () => invoke('active'),
};
