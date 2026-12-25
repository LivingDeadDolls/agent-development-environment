import { Channel, invoke } from '@tauri-apps/api/core';
import type { Change } from '../../domain/chat.ts';
import type { ChatPort } from '../../ports/chat.ts';

/** CLI と同じ名前と引数で頼む（crates/app-core/src/commands/chats.rs）。会話は、番号を文字で渡す。 */
const run = <T = void>(action: string, chat: number, args: object = {}) => invoke<T>('run_command', { id: `chat.${action}`, args: { chat: String(chat), ...args } });

export const tauriChats: ChatPort = {
  async listen(chat, within, hear) {
    const screen = new Channel<Change>();
    screen.onmessage = hear;
    const listener = await invoke<number>('listen_chat', { chat, within, screen });
    return () => {
      screen.onmessage = () => {};
      void invoke('leave_chat', { chat, listener });
    };
  },
  items: (chat, within, before) => invoke('chat_items', { chat, within, before }),
  find: (chat, text) => invoke('search_chat', { chat, text }),
  detail: (chat, number) => invoke('chat_detail', { chat, number }),
  wake: (chat) => invoke('wake_chat', { chat }),
  setUp: (chat) => run('setup', chat),
  sendDraft: (chat, text, { now = false, instead }) => invoke('send_chat_draft', { chat, text, now, instead: instead ?? null }),
  keep: (chat, text) => invoke('keep_chat_draft', { chat, text }),
  shelve: (chat, text) => invoke('shelve_draft', { chat, text }),
  unshelve: (chat, at, text) => invoke('unshelve_draft', { chat, at, text }),
  sendToMany: (chat, text, agents) => invoke('send_to_many', { chat, text, agents }),
  attachFiles: (chat, paths) => invoke('attach_files', { chat, paths }),
  attachImage: (chat, name, data) => invoke('attach_image', { chat, name, data }),
  chooseAttachments: () => invoke('choose_attachments'),
  detach: (chat, id) => invoke('detach', { chat, id }),
  attach: (to, context) => invoke('run_command', { id: 'chat.attach', args: { ...to, ...context } }),
  attachSecret: (chat, name, value) => invoke('attach_secret', { chat, name, value }),
  answerSecret: (chat, id, value) => invoke('answer_secret', { chat, id, value }),
  text: (chat, id) => invoke('attached_text', { chat, id }),
  annotate: (chat, id, note) => invoke('annotate', { chat, id, note }),
  image: (chat, id, small) => invoke('attached_image', { chat, id, small }),
  sent: (chat, before) => invoke('sent_prompts', { chat, before }),
  requeue: (chat, waiting, { place, ...change }) => run('requeue', chat, { waiting, ...change, ...(place !== undefined && { place: place + 1 }) }),
  unqueue: (chat, waiting) => run('unqueue', chat, { waiting }),
  merge: (chat) => run('merge', chat),
  hold: (chat, id) => invoke('hold_waiting', { chat, id }),
  resume: (chat) => run('continue', chat),
  fork: (chat, number) => run('fork', chat, { at: number }),
  switchAgent: (chat, agent) => run('switch', chat, { agent }),
  again: (chat) => run('again', chat),
  hand: (chat, agent) => run('hand', chat, { agent }),
  side: (chat) => run('side', chat),
  bring: (chat) => run('bring', chat),
  waitForQuota: (chat, on) => invoke('wait_for_quota', { chat, on }),
  plan: (chat, number) => invoke('plan_chat', { chat, number }),
  move: (chat, number, files, seen) => invoke('move_chat', { chat, number, files, seen }),
  show: (chat) => run('show', chat),
  compact: (chat) => run('compact', chat),
  clear: (chat) => run('clear', chat),
  restart: (chat) => run('restart', chat),
  // 画面では、押したときに確かめている
  remove: (chat) => run('remove', chat, { force: true }),
  stop: (chat) => run('stop', chat),
  stopSubagent: (chat, subagent) => run('stop', chat, { subagent }),
  answer: (chat, number, answer) => run('answer', chat, { ask: number, answer }),
  choose: (chat, option, value) => run('set', chat, { option, value }),
  branch: (task) => invoke('current_branch', { task }),
  list: (task) => invoke('run_command', { id: 'chat.list', args: { task } }),
};
