import { Channel, invoke } from '@tauri-apps/api/core';
import type { TerminalPort } from '../../ports/terminal.ts';

/** 描き終えた量を、これだけたまるごとに知らせる（1 文字ごとに呼び出さないため）。core が追いついたとみなす量より小さくする */
const REPORT = 256 * 1024;

export const tauriTerminals: TerminalPort = {
  async open(task, size, sink) {
    // 出力は生のバイトで届く
    const screen = new Channel<ArrayBuffer | 'earlier' | 'exit'>();
    let earlier = false;
    let drawn = 0;
    let reported = 0;
    screen.onmessage = (message) => {
      if (message === 'exit') return sink.exit();
      if (message === 'earlier') {
        earlier = true;
        return;
      }
      sink.data(new Uint8Array(message), earlier, () => {
        drawn += message.byteLength;
        if (drawn - reported < REPORT) return;
        reported = drawn;
        void opened.then((listener) => invoke('terminal_drawn', { task, listener, bytes: reported }));
      });
      earlier = false;
    };
    const opened = invoke<number>('open_terminal', { task, size, screen });
    const listener = await opened;
    return {
      write: (data) => void invoke('write_terminal', { task, data: Array.from(data) }),
      resize: (size) => void invoke('resize_terminal', { task, size }),
      detach: () => void invoke('detach_terminal', { task, listener }),
    };
  },
};
