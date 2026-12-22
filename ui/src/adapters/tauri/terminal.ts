import { Channel, invoke } from '@tauri-apps/api/core';
import type { TerminalPort } from '../../ports/terminal.ts';

export const tauriTerminals: TerminalPort = {
  async open(task, size, sink) {
    // 出力は生のバイト、シェルの終わりは null で届く
    const screen = new Channel<ArrayBuffer | null>();
    let earlier = true;
    screen.onmessage = (message) => {
      if (message === null) return sink.exit();
      sink.data(new Uint8Array(message), earlier);
      earlier = false;
    };
    const listener = await invoke<number>('open_terminal', { task, size, screen });
    return {
      write: (data) => void invoke('write_terminal', { task, data }),
      resize: (size) => void invoke('resize_terminal', { task, size }),
      detach: () => void invoke('detach_terminal', { task, listener }),
    };
  },
};
