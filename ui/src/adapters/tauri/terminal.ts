import { Channel, invoke } from '@tauri-apps/api/core';
import type { TerminalPort } from '../../ports/terminal.ts';

/** 描き終えた量を、これだけたまるごとに知らせる（1 文字ごとに呼び出さないため）。core が追いついたとみなす量より小さくする */
const REPORT = 256 * 1024;

// 短い打鍵だけをまとめる。PTY が長い行として扱う 1024 バイトには届かせない。
const BATCH = 256;
interface Batch {
  listener: number;
  bytes: Uint8Array;
  length: number;
}

// Tauri が送信に失敗すると postMessage で送り直す。その間に次の入力や切断が追い越さないようにする。
const pending = new Map<string, { sent: Promise<void>; batch?: Batch }>();

export const tauriTerminals: TerminalPort = {
  async open(task, pane, size, restart, sink) {
    const key = `${task}.${pane}`;
    const previous = pending.get(key);
    if (previous) await previous.sent;
    const send = (run: () => Promise<void>, batch?: Batch) => {
      const last = pending.get(key);
      const start = () => {
        next.batch = undefined;
        return run();
      };
      const sent = (last ? last.sent.then(start) : run()).catch(reportError);
      const next = { sent, batch };
      pending.set(key, next);
      void sent.then(() => {
        if (pending.get(key) === next) pending.delete(key);
      });
    };
    // 出力は生のバイトで届く。描き直しは 'redraw' の後の 2 つ
    const screen = new Channel<ArrayBuffer | 'redraw' | 'exit' | 'lost'>();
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
      if (message === 'exit' || message === 'lost') return sink[message]();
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
    const write = (bytes: Uint8Array, reply: boolean) =>
      invoke<void>('write_terminal', bytes, { headers: { 'x-listener': String(listener), 'x-reply': String(reply) } });
    return {
      write(data, reply) {
        // 応答待ちのときだけ、まだ送っていない末尾に足す。Enter は PTY が末尾の CR を見るので分ける。
        const last = pending.get(key);
        if (last && !reply && data.length > 0 && data.length <= 8 && !data.includes(13)) {
          const tail = last.batch;
          if (tail && tail.listener === listener && tail.length + data.length <= BATCH) {
            tail.bytes.set(data, tail.length);
            tail.length += data.length;
            return;
          }
          const batch = { listener, bytes: new Uint8Array(BATCH), length: data.length };
          batch.bytes.set(data);
          send(() => write(batch.bytes.subarray(0, batch.length), false), batch);
          return;
        }
        // 待つ間に書き換わらないよう、渡された範囲だけ写す。
        const bytes = data.slice();
        send(() => write(bytes, reply));
      },
      resize: (size) => send(() => invoke('resize_terminal', { listener, size })),
      detach: () => send(() => invoke('detach_terminal', { listener, drawn })),
    };
  },
  findFiles: (task, pane, texts) => invoke('find_files', { task, pane, texts }),
  openLink: (task, pane, link, at) => invoke('open_link', { task, pane, link, at }),
  tidy: (tab, how) => invoke('run_command', { id: `tab.${how}`, args: { tab } }),
  replaceHost: () => invoke('replace_terminals'),
};
