import { FitAddon } from '@xterm/addon-fit';
import { WebglAddon } from '@xterm/addon-webgl';
import { Terminal } from '@xterm/xterm';
import '@xterm/xterm/css/xterm.css';
import type { TerminalSize } from '../../ports/terminal.ts';

/** 端末の画面。xterm.js を知っているのはこのファイルだけ。 */
export interface Screen {
  size(): TerminalSize;
  /** 出力を描く。earlier なら、まっさらにしてから描く。描き終えたら drawn を呼ぶ */
  draw(bytes: Uint8Array, earlier: boolean, drawn: () => void): void;
  focus(): void;
  dispose(): void;
}

interface Options {
  /** 読み上げの名前 */
  label: string;
  /** 利用者が打った・貼った・マウスで操作したもの */
  onInput(data: Uint8Array): void;
  onResize(size: TerminalSize): void;
}

/** 端末への問い合わせに、xterm.js が自動で返す答え */
const REPLY = /^\x1b(?:\[[?>]?[\d;]*\$?[cnRy]|[\]P].)/;

/** 要素いっぱいに広がる画面を作る。文字と背景は要素の色に合わせる。 */
export function createScreen(host: HTMLElement, { label, onInput, onResize }: Options): Screen {
  Terminal.strings.promptLabel = label;
  const theme = () => {
    const { backgroundColor: background, color } = getComputedStyle(host);
    return { background, foreground: color, cursor: color };
  };
  // shortcut: 値は決め打ち。設定（config）を作るときに外から渡す
  const term = new Terminal({
    fontFamily: "Menlo, 'Terminal CJK', monospace",
    fontSize: 12,
    cursorBlink: true,
    scrollback: 5000,
    theme: theme(),
  });
  const fit = new FitAddon();
  term.loadAddon(fit);
  term.open(host);
  // 罫線とブロック文字がすき間なくつながり、大量の出力も速い。使えない・途中で失われたら、標準の描画に戻る
  try {
    const webgl = new WebglAddon();
    webgl.onContextLoss(() => webgl.dispose());
    evenCellWidth(term);
    term.loadAddon(webgl);
  } catch (e) {
    console.warn(e);
  }
  fit.fit();

  /** 直前までの出力を描いている */
  let replaying = false;
  term.onData((data) => {
    // 直前までの出力の中の問い合わせには、前の画面がもう答えている。もう一度送ると、プロンプトに打たれてしまう
    if (!(replaying && REPLY.test(data))) onInput(new TextEncoder().encode(data));
  });
  // 古い形式のマウスの通知。1 文字が 1 バイト
  term.onBinary((data) => onInput(Uint8Array.from(data, (c) => c.charCodeAt(0))));
  term.onResize(onResize);

  const resized = new ResizeObserver(() => fit.fit());
  resized.observe(host);
  const dark = matchMedia('(prefers-color-scheme: dark)');
  const recolor = () => (term.options.theme = theme());
  dark.addEventListener('change', recolor);

  return {
    size: () => ({ cols: term.cols, rows: term.rows }),
    draw(bytes, earlier, drawn) {
      // 端末の初期化（ESC c）。まだ描いていない出力の後に効くよう、出力として流す
      if (earlier) term.write('\x1bc', () => (replaying = true));
      term.write(bytes, () => {
        if (earlier) replaying = false;
        drawn();
      });
    },
    focus: () => term.focus(),
    dispose() {
      resized.disconnect();
      dark.removeEventListener('change', recolor);
      term.dispose();
    },
  };
}

/**
 * WebGL の描画は、ます目の幅を「文字の幅 × 画素の比」の切り捨てで決める。幅が奇数だと、半分や 4 分の 1 のブロック文字の
 * 境目が 0.5 画素に来てにじみ、すき間の線に見える。奇数なら字間を 1 画素足して偶数にする。
 * WebGL を読み込む前に呼ぶ（読み込んだ後に字間を変えると描画が止まる）。
 * shortcut: xterm.js の内部を読み、開いたときに 1 回だけ決める。画素の比が違う画面へ移してすき間が出たら見直す
 */
function evenCellWidth(term: Terminal): void {
  const width = (term as unknown as { _core?: { _charSizeService?: { width?: number } } })._core?._charSizeService?.width;
  if (width && Math.floor(width * devicePixelRatio) % 2 === 1) term.options.letterSpacing = 1;
}
