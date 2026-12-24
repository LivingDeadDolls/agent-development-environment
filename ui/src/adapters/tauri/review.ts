import { invoke } from '@tauri-apps/api/core';
import type { ReviewPort } from '../../ports/review.ts';

export const tauriReview: ReviewPort = {
  read: (task) => invoke('review', { task }),
  act: (task, act) => invoke('change_review', { task, act }),
  places: (task, from, to) => invoke('note_places', { task, from, to }),
  
  send: (task, to) => invoke('run_command', { id: 'note.send', args: { task, ...to } }),
  ask: (task, to, text) => invoke('ask_agent', { task, tab: 'tab' in to ? to.tab : null, agent: 'agent' in to ? to.agent : null, chat: 'chat' in to && to.chat, text }),
};
