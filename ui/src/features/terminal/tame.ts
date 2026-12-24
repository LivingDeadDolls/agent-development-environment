import type { Terminal } from '@xterm/xterm';

/** xterm.js が固まる・描かなくなる出力を、同じ意味で困らないものに直してから任せる。 */
export function tame(term: Terminal, largest: number): void {
  // 公開の registerCsiHandler は引数の写ししか渡さないので、内部の口を使う（tame.test.ts で気づける）
  const { _core: core } = term as unknown as { _core: { _bufferService: { isUserScrolling: boolean }; buffers: { alt: { lines: { length: number; maxLength: number } } }; registerCsiHandler(id: { prefix?: string; final: string }, act: (args: { params: Int32Array }) => boolean): void } };
  // 大きすぎる回数（スクロール、行の挿入と削除、直前の文字の繰り返し、タブの移動）は、その数だけ繰り返し、画面全体が固まる。
  // 行のものは特に遅く、画面の行数を超えた分は、何も変えない
  for (const final of 'STLMbIZ') core.registerCsiHandler({ final }, ({ params }) => ((params[0] = Math.min(params[0]!, 'STLM'.includes(final) ? term.rows : largest)), false));
  // 右下の隅での「ここまでを消す」（1）は、例外が出て続きを描かなくなることがある。同じ意味の「全部を消す」（2）にする
  for (const prefix of [undefined, '?'])
    core.registerCsiHandler({ prefix, final: 'J' }, ({ params }) => {
      if (params[0] === 1 && term.buffer.active.cursorX >= term.cols - 1 && term.buffer.active.cursorY >= term.rows - 1) params[0] = 2;
      // 履歴を消すと、さかのぼって読んでいた所も無くなる。覚えたままだと、一番上に飛んだまま、続きを追わない
      // （https://github.com/xtermjs/xterm.js/issues/6046）
      if (params[0] === 3 && term.buffer.active.type === 'normal') core._bufferService.isUserScrolling = false;
      return false;
    });
  // 使っていない間の全画面用の行は、増やしたときの上限だけが残る。次に使うと行が足りず、例外が出て描かなくなる
  // （https://github.com/xtermjs/xterm.js/issues/6163）
  term.onResize(({ rows }) => {
    const { lines } = core.buffers.alt;
    if (!lines.length) lines.maxLength = rows;
  });
}
