/** 検索の部品（@xterm/addon-search）の中で、行を探すところ。 */
interface Engine {
  _terminal: { cols: number; buffer: { active: { getLine(y: number): { isWrapped: boolean } | undefined } } };
  _lineCache: { getLineFromCache(row: number): [text: string, offsets: number[]] | undefined };
  find(...args: unknown[]): unknown;
  findNextWithSelection(...args: unknown[]): unknown;
  findPreviousWithSelection(...args: unknown[]): unknown;
  _findInLine(term: string, at: { startRow: number; startCol: number }, options?: object, reverse?: boolean): unknown;
  _bufferColsToStringOffset(row: number, cols: number): number;
}

/**
 * 折り返した長い行（1 行の JSON など）を探しても、固まらないようにする。元のままだと、折り返した行の 1 つずつで、
 * 行の全体を先頭から読み直す。見つかるものは変わらない（search.test.ts。端で折り返した全角の文字の後だけは、元のものが 1 つ飛ばす）。
 * shortcut: 部品の内部を差し替える。https://github.com/xtermjs/xterm.js/pull/6149 が入った版にしたら消す
 */
export function speedUpSearch(addon: object): void {
  const engine = (addon as { _engine: Engine })._engine;
  const { _findInLine: findInLine, _bufferColsToStringOffset: toOffset } = engine;
  /** 探し始めの行。折り返しの途中からでも、必ず探す */
  let first = false;
  for (const name of ['find', 'findNextWithSelection', 'findPreviousWithSelection'] as const) {
    const find = engine[name];
    engine[name] = (...args) => {
      first = true;
      return find.apply(engine, args);
    };
  }
  engine._findInLine = (term, at, options, reverse) => {
    // 折り返しの先頭から探したときに、もう見た行。先頭の行は、その前が流れて消えていることがある
    const seen = !first && !reverse && at.startCol === 0 && at.startRow > 0 && engine._terminal.buffer.active.getLine(at.startRow)?.isWrapped;
    first = false;
    return seen ? undefined : findInLine.call(engine, term, at, options, reverse);
  };
  engine._bufferColsToStringOffset = (row, cols) => {
    const [, offsets] = engine._lineCache.getLineFromCache(row) ?? [];
    const rows = Math.floor(cols / engine._terminal.cols);
    if (!offsets || !rows) return toOffset.call(engine, row, cols);
    // 行の終わりより後ろは、どこでも同じ
    if (rows >= offsets.length) return offsets.at(-1)! + engine._terminal.cols;
    return offsets[rows]! + toOffset.call(engine, row + rows, cols % engine._terminal.cols);
  };
}
