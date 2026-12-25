import { getVersion } from '@tauri-apps/api/app';
import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import type { Change, HostPort, MenuCommand, Notice } from '../../ports/host.ts';

export const tauriHost: HostPort = {
  messages: () => invoke('messages'),
  version: getVersion,
  readings: (texts) => invoke('readings', { texts }),
  // 記録に失敗したことを記録しようとして、繰り返さないように
  logError: (message) => invoke<void>('log_error', { message }).catch(() => {}),
  copy: (text) => void invoke('copy_text', { text }),
  paste: () => void invoke('paste_clipboard'),
  saveText: (name, text) => invoke('save_text', { name, text }),
  // 読めなければ、何も無いのと同じ
  clipboardFiles: () => invoke<string[]>('clipboard_files').catch(() => []),
  keepFiles: (paths) => invoke<string[]>('keep_files', { paths }).catch(() => paths),
  onMenu(act) {
    const listening = listen<MenuCommand>('menu', ({ payload }) => act(payload));
    return () => void listening.then((stop) => stop());
  },
  act: (id) => void invoke('act', { id }),
  nextKeys: () => invoke('next_keys'),
  stopKeys: () => void invoke('stop_keys'),
  composing: (on) => void invoke('composing', { on }),
  onChange(act) {
    const listening = listen<Change>('changed', ({ payload }) => act(payload));
    // 画面が読んだ後、聞き始めるまでに変わったもの（裏で見つけたエージェントなど）は届かないので、1 回読み直す
    void listening.then(() => act({ kind: 'config' }));
    return () => void listening.then((stop) => stop());
  },
  onNotice(act) {
    const listening = listen<Notice>('notice', ({ payload }) => act(payload));
    return () => void listening.then((stop) => stop());
  },
  onNoticeOpened(act) {
    const listening = listen('notice-opened', act);
    return () => void listening.then((stop) => stop());
  },
  openNotice: (id) => invoke('open_notice', { id }),
  showTab: (tab) => invoke('run_command', { id: 'tab.focus', args: { tab } }),
  openNoticeSettings: () => void invoke('open_notice_settings'),
  openAccessSettings: () => void invoke('open_access_settings'),
  wantedProject: () => invoke('wanted_project'),
  commandLink: () => invoke('command_link'),
  setCommandLink: (on) => invoke('set_command_link', { on }),
  copyFiles: (files) => void invoke('copy_file_items', { files }),
  pastedFiles: () => invoke('pasted_files'),
  dragFiles: (files) => void invoke('drag_files', { files }),
  onDrag(act) {
    const over = listen<{ position: { x: number; y: number } }>('tauri://drag-over', ({ payload }) => act(payload.position));
    const leave = listen('tauri://drag-leave', () => act(null));
    return () => void [over, leave].forEach((one) => void one.then((stop) => stop()));
  },
  onDrop(act) {
    // 位置は、macOS では CSS の px と同じ単位で届く（型の名前は物理の画素だが、wry は変換していない）
    const listening = listen<{ paths: string[]; position: { x: number; y: number } }>('tauri://drag-drop', ({ payload }) => act(payload.paths, payload.position.x, payload.position.y));
    return () => void listening.then((stop) => stop());
  },
};
