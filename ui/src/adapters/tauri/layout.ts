import { invoke } from '@tauri-apps/api/core';
import type { LayoutPort } from '../../ports/layout.ts';

export const tauriLayout: LayoutPort = {
  layout: (task) => invoke('layout', { task }),
  addGroup: (task) => invoke('add_group', { task }),
  splitPane: (task, pane, side) => invoke('split_pane', { task, pane, side }),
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
  running: () => invoke('running'),
  panesBusy: (task, panes) => invoke('panes_busy', { task, panes }),
  paneFronts: (task, panes, seen) => invoke('pane_fronts', { task, panes, seen }),
  statuses: () => invoke('statuses'),
};
