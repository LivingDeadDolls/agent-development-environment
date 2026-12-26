/** 折り返しをつないだ 1 行と、それぞれの行の始まりが、何文字目か */
type Line = [text: string, offsets: number[]];
/** 検索の部品（@xterm/addon-search）の中で、行を探すところ。 */
interface Engine {
  _terminal: { cols: number; buffer: { active: { getLine(y: number): { isWrapped: boolean } | undefined } } };
  _lineCache: { getLineFromCache(row: number): Line | undefined; setLineInCache(row: number, line: Line): void; translateBufferLineToStringWithWrap(row: number, trim: boolean): Line };
  find(...args: unknown[]): unknown;
  findNextWithSelection(...args: unknown[]): unknown;
  findPreviousWithSelection(...args: unknown[]): unknown;
  _findInLine(term: string, at: { startRow: number; startCol: number }, options?: { regex?: boolean; caseSensitive?: boolean }, reverse?: boolean): unknown;
  _bufferColsToStringOffset(row: number, cols: number): number;
}

/** 1 行の中で、正規表現に当たる所の全部。空の文字に当たるものは除く。 */
function installPatterns(engine: Engine) {
  let known = new WeakMap<Line, { index: number; text: string }[]>();
  let last = '';
  return (row: number, term: string, caseSensitive: boolean) => {
    if (last !== `${caseSensitive} ${term}`) known = new WeakMap();
    last = `${caseSensitive} ${term}`;
    let line = engine._lineCache.getLineFromCache(row);
    if (!line) engine._lineCache.setLineInCache(row, (line = engine._lineCache.translateBufferLineToStringWithWrap(row, true)));
    let found = known.get(line);
    if (!found) {
      found = Array.from(line[0].matchAll(new RegExp(term, caseSensitive ? 'g' : 'gi')), ({ 0: text, index }) => ({ index, text })).filter(({ text }) => text);
      known.set(line, found);
    }
    return found;
  };
}

/**
 * 折り返した長い行（1 行の JSON など）を探しても、固まらないようにする。元のままだと、折り返した行の 1 つずつで、
 * 行の全体を先頭から読み直す。見つかるものは変わらない（search.test.ts。端で折り返した全角の文字の後だけは、元のものが 1 つ飛ばす）。
 * 正規表現は、部品に任せず、1 行を 1 回だけ読む。部品は、見つけた所の途中からも探し直し、行の途中を ^ とみなす。
 * shortcut: 部品の内部を差し替える。https://github.com/xtermjs/xterm.js/pull/6149 が入った版にしたら消す
 */
export function speedUpSearch(addon: object): void {
  const search = addon as { _engine: Engine; _highlightAllMatches(...args: unknown[]): void };
  const { _engine: engine, _highlightAllMatches: highlight } = search;
  const { _findInLine: findInLine, _bufferColsToStringOffset: toOffset } = engine;
  // 全件に印を付ける間だけ、直前の find で折り返しをたどった範囲を覚える
  let span: { head: number; end?: number } | undefined;
  search._highlightAllMatches = (...args) => {
    span = { head: 0 };
    try {
      highlight.apply(search, args);
    } finally {
      span = undefined;
    }
  };
  /** 探し始めの行。折り返しの途中からでも、必ず探す */
  let first = false;
  const patterns = installPatterns(engine);
  /** 正規表現で見つけた所。部品には、そこにある文字を、ただの文字として探させ、画面のどこかを数えさせる */
  let place: number | undefined;
  for (const name of ['find', 'findNextWithSelection', 'findPreviousWithSelection'] as const) {
    const find = engine[name];
    engine[name] = (...args) => {
      first = true;
      return find.apply(engine, args);
    };
  }
  engine._findInLine = (term, at, options, reverse) => {
    if (!first && !reverse && at.startCol > 0) {
      // 折り返しの途中から探すと、部品は 1 行戻って桁数を足し、ここを呼び直す。
      // その先は繰り返しで戻り、前にたどった所まで来たら一度で先頭へ戻る
      const end = at.startRow;
      while (at.startRow !== span?.end && engine._terminal.buffer.active.getLine(at.startRow)?.isWrapped) at.startRow--;
      if (span) {
        if (at.startRow === span.end) at.startRow = span.head;
        else span.head = at.startRow;
        span.end = end;
      }
      at.startCol += (end - at.startRow) * engine._terminal.cols;
    }
    // 折り返しの先頭から探したときに、もう見た行。先頭の行は、その前が流れて消えていることがある
    const seen = !first && !reverse && at.startCol === 0 && at.startRow > 0 && engine._terminal.buffer.active.getLine(at.startRow)?.isWrapped;
    first = false;
    if (seen) return undefined;
    // 折り返しの続きの行なら、部品が、先頭の行まで戻ってから、もう一度ここに来る
    if (!options?.regex || engine._terminal.buffer.active.getLine(at.startRow)?.isWrapped) return findInLine.call(engine, term, at, options, reverse);
    // 先に読む。行の写しができる前は、折り返した行の何文字目からかを、正しく数えられない
    const found = patterns(at.startRow, term, !!options.caseSensitive);
    const from = engine._bufferColsToStringOffset(at.startRow, at.startCol);
    const match = reverse ? found.findLast(({ index, text }) => index + text.length <= from) : found.find(({ index }) => index >= from);
    if (!match) return undefined;
    place = match.index;
    try {
      return findInLine.call(engine, match.text, { startRow: at.startRow, startCol: 0 }, { caseSensitive: true });
    } finally {
      place = undefined;
    }
  };
  engine._bufferColsToStringOffset = (row, cols) => {
    if (place !== undefined) return place;
    const [, offsets] = engine._lineCache.getLineFromCache(row) ?? [];
    const rows = Math.floor(cols / engine._terminal.cols);
    if (!offsets || !rows) return toOffset.call(engine, row, cols);
    // 行の終わりより後ろは、どこでも同じ
    if (rows >= offsets.length) return offsets.at(-1)! + engine._terminal.cols;
    return offsets[rows]! + toOffset.call(engine, row + rows, cols % engine._terminal.cols);
  };
}
