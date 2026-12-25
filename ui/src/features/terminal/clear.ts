import type { Terminal } from '@xterm/xterm';

/** 画面を消す印（`ESC ] 7998 BEL`）。番号は、このアプリの中だけのもの（crates/terminal/src/settings.rs の CLEAR と同じ） */
const CLEAR = 7998;

/**
 * 印が届いたら、画面と、流れて消えた行を消し、カーソルのある行（折り返していれば、その始まりから）だけを一番上に残す。
 * 公開の clear() は、折り返した行の、カーソルのある所だけを残すので、使えない。
 */
export function installClear(term: Terminal): void {
  type Act = (args: { params: number[] }) => void;
  const { _core: core } = term as unknown as { _core: { _bufferService: { isUserScrolling: boolean }; _inputHandler: Record<'scrollUp' | 'cursorUp' | 'eraseInDisplay', Act> } };
  term.parser.registerOscHandler(CLEAR, () => {
    const { active } = term.buffer;
    // 全画面の表示は、消しても、中のプログラムが描き直さない
    if (active.type === 'alternate') return true;
    let row = active.cursorY;
    while (row && active.getLine(active.baseY + row)?.isWrapped) row--;
    const { _inputHandler: handler } = core;
    if (row) {
      handler.scrollUp({ params: [row] });
      handler.cursorUp({ params: [row] });
    }
    handler.eraseInDisplay({ params: [3] });
    // さかのぼって読んでいた所も、もう無い（tame.ts と同じ）
    core._bufferService.isUserScrolling = false;
    term.clearSelection();
    return true;
  });
}
