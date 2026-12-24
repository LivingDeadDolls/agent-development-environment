/** 表の行の、表より前の部分。字下げ・引用の印・（1 行目なら）箇条書きの印 */
export const leadOf = (line: string): string => /^[\s>]*(?:(?:[-*+]|\d+[.)])\s+(?=\|))?/.exec(line)![0];

/** Markdown の表の 1 行を、セルに分ける。`\|` は、区切りではなく、中身の文字。 */
export function splitRow(line: string): string[] {
  const inner = line.trim().replace(/^\|/, '').replace(/(^|[^\\])\|$/, '$1');
  return inner.split(/(?<!\\)\|/).map((cell) => cell.trim());
}

/** 見出しの下の行（`| --- | :-: |`）か */
export const isRule = (line: string): boolean => /^\s*\|?\s*:?-+:?\s*(\|\s*:?-+:?\s*)*\|?\s*$/.test(line) && line.includes('-');
/** 表の行か。区切りが無ければ、表ではない */
export const isRow = (line: string): boolean => /(?<!\\)\|/.test(line);

/** 文字の幅。全角は 2 つ分 */
const wide = (text: string): number => [...text].reduce((all, c) => all + (c > '\u2e7f' ? 2 : 1), 0);

/** 桁をそろえて書き直す。rows は、見出し・見出しの下の行・中身の順。足りないセルは、空で足す。 */
export function formatTable(rows: string[][]): string[] {
  const columns = Math.max(...rows.map((row) => row.length));
  const cells = rows.map((row) => Array.from({ length: columns }, (_, i) => row[i] ?? ''));
  const widths = Array.from({ length: columns }, (_, i) => Math.max(3, ...cells.map((row, at) => (at === 1 ? 0 : wide(row[i])))));
  const ruled = (cell: string, width: number) => {
    const [left, right] = [cell.startsWith(':'), cell.endsWith(':') && cell.length > 1];
    return `${left ? ':' : '-'}${'-'.repeat(width - 2)}${right ? ':' : '-'}`;
  };
  return cells.map((row, at) => `| ${row.map((cell, i) => (at === 1 ? ruled(cell, widths[i]) : cell + ' '.repeat(widths[i] - wide(cell)))).join(' | ')} |`);
}

/** 表の中のセル。row は、見出しが 0、見出しの下の行が 1 */
export interface At {
  row: number;
  column: number;
}

/** 行の中の位置（何文字目か）が、何番目のセルか。 */
export function columnAt(line: string, offset: number): number {
  const bars = [...line.slice(0, offset).matchAll(/(?<!\\)\|/g)].length;
  return Math.max(0, bars - (/^\s*\|/.test(line) ? 1 : 0));
}

/** そのセルの中身の、行の中での範囲。 */
export function cellRange(line: string, column: number): { from: number; to: number } {
  const bars = [...line.matchAll(/(?<!\\)\|/g)].map(({ index }) => index);
  const first = /^\s*\|/.test(line) ? 0 : -1;
  const [start, end] = [(bars[column + first] ?? -1) + 1, bars[column + first + 1] ?? line.length];
  const text = line.slice(start, end);
  const from = start + (text.trim() ? text.length - text.trimStart().length : Math.min(1, text.length));
  return { from, to: from + text.trim().length };
}

/** 隣のセル。見出しの下の行は飛ばす。最後のセルの次は、新しい行（grown）。最初のセルの前は、無い（null）。 */
export function nextCell(rows: string[][], { row, column }: At, by: 1 | -1): (At & { grown: boolean }) | null {
  const columns = rows[0].length;
  let next = { row, column: column + by };
  if (next.column >= columns) next = { row: row + 1, column: 0 };
  else if (next.column < 0) next = { row: row - 1, column: columns - 1 };
  if (next.row === 1) next.row += by;
  if (next.row < 0) return null;
  return { ...next, grown: next.row >= rows.length };
}
