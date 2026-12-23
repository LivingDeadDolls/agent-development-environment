import { invoke } from '@tauri-apps/api/core';
import type { LayoutPort } from '../../ports/layout.ts';

export const tauriLayout: LayoutPort = {
  layout: (task) => invoke('layout', { task }),
  addTab: (task, pane) => invoke('add_tab', { task, pane }),
  splitPane: (task, pane, side) => invoke('split_pane', { task, pane, side }),
  closeTab: (task, tab) => invoke('close_tab', { task, tab }),
  selectTab: (task, tab) => invoke('select_tab', { task, tab }),
  moveTab: (task, tab, index) => invoke('move_tab', { task, tab, index }),
  moveTabTo: (task, tab, pane, side) => invoke('move_tab_to', { task, tab, pane, side }),
  equalizePanes: (task) => invoke('equalize_panes', { task }),
  resizeSplit: (task, split, ratio) => invoke('resize_split', { task, split, ratio }),
  running: () => invoke('running'),
  tabBusy: (task, tab) => invoke('tab_busy', { task, tab }),
  tabCommands: (task, tabs) => invoke('tab_commands', { task, tabs }),
};
