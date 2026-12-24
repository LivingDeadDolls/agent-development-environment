import { Channel, invoke } from '@tauri-apps/api/core';
import type { TerminalPort } from '../../ports/terminal.ts';

/** 描き終えた量を、これだけたまるごとに知らせる（1 文字ごとに呼び出さないため）。core が追いついたとみなす量より小さくする */
const REPORT = 256 * 1024;

export const tauriTerminals: TerminalPort = {
  async open(task, pane, size, restart, sink) {
    // 出力は生のバイトで届く。描き直しは 'redraw' の後の 2 つ
    const screen = new Channel<ArrayBuffer | 'redraw' | 'exit' | 'stopped' | 'lost'>();
    let redraw: Uint8Array[] | null = null;
    let drawn = 0;
    let reported = 0;
    const report = (bytes: number) => () => {
      drawn += bytes;
      if (drawn - reported < REPORT) return;
      reported = drawn;
      void opened.then((listener) => invoke('terminal_drawn', { listener, drawn: reported }));
    };
    screen.onmessage = (message) => {
      if (message === 'exit' || message === 'stopped' || message === 'lost') return sink[message]();
      if (message === 'redraw') {
        redraw = [];
        return;
      }
      const bytes = new Uint8Array(message);
      if (!redraw) return sink.data(bytes, report(bytes.length));
      redraw.push(bytes);
      if (redraw.length < 2) return;
      const [seen, unseen] = redraw;
      redraw = null;
      sink.redraw(seen, unseen, report(seen.length + unseen.length));
    };
    const opened = invoke<number>('open_terminal', { task, pane, size, restart, screen });
    const listener = await opened;
    return {
      write: (data, reply) => void invoke('write_terminal', { listener, data: Array.from(data), reply }),
      resize: (size) => void invoke('resize_terminal', { listener, size }),
      detach: () => void invoke('detach_terminal', { listener, drawn }),
    };
  },
  findFiles: (task, pane, texts) => invoke('find_files', { task, pane, texts }),
  openLink: (task, pane, link, at) => invoke('open_link', { task, pane, link, at }),
  tidy: (tab, how) => invoke('run_command', { id: `tab.${how}`, args: { tab } }),
  replaceHost: () => invoke('replace_terminals'),
};
