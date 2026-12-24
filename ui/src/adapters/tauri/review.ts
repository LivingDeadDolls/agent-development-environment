import { invoke } from '@tauri-apps/api/core';
import type { ReviewPort } from '../../ports/review.ts';

export const tauriReview: ReviewPort = {
  read: (task) => invoke('review', { task }),
  act: (task, act) => invoke('change_review', { task, act }),
  places: (task, from, to) => invoke('note_places', { task, from, to }),
  usualBase: (project, name) => invoke('run_command', { id: 'config.set', args: { key: 'changes.base', value: name ?? '', project } }),
  send: (task, to) => invoke('run_command', { id: 'note.send', args: { task, ...to } }),
};
