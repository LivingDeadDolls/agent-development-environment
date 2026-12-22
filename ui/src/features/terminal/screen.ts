import { FitAddon } from '@xterm/addon-fit';
import { WebglAddon } from '@xterm/addon-webgl';
import { Terminal } from '@xterm/xterm';
import '@xterm/xterm/css/xterm.css';

/** 要素いっぱいに広がる xterm.js の画面を作る。label は読み上げの名前。 */
export function createScreen(host: HTMLElement, label: string) {
  Terminal.strings.promptLabel = label;
  // shortcut: フォントと色は決め打ち。設定（config）を作るときに外から渡す
  const term = new Terminal({
    fontFamily: 'Menlo, monospace',
    fontSize: 13,
    scrollback: 10_000,
    theme: { background: '#1e1e1e', foreground: '#e6e6e6' },
  });
  const fit = new FitAddon();
  term.loadAddon(fit);
  term.open(host);
  // 罫線とブロック文字がすき間なくつながり、大量の出力も速い。使えない・途中で失われたら、標準の描画に戻る
  try {
    const webgl = new WebglAddon();
    webgl.onContextLoss(() => webgl.dispose());
    term.loadAddon(webgl);
  } catch (e) {
    console.warn(e);
  }
  fit.fit();
  const resized = new ResizeObserver(() => fit.fit());
  resized.observe(host);
  return {
    term,
    dispose() {
      resized.disconnect();
      term.dispose();
    },
  };
}
