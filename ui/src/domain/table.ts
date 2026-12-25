/** セル 1 つ。from と to は、元の文字の中の範囲（" があれば、それも含む） */
export interface Cell {
  from: number;
  to: number;
  text: string;
}
/** 元の文字の変更 1 つ */
export interface Change {
  from: number;
  to: number;
  insert: string;
}

/** 区切りの文字。.tsv はタブ。ほかは、1 行目に一番多いもの */
export function separatorOf(path: string, text: string): string {
  if (/\.tsv$/i.test(path)) return '\t';
  const first = text.slice(0, text.search(/\n|$/)).replace(/"[^"]*"/g, '');
  const count = (one: string) => first.split(one).length;
  return [',', ';', '\t', '|'].reduce((best, one) => (count(one) > count(best) ? one : best));
}

/** 元の文字を、行とセルに分ける（RFC 4180。" で囲んだ中の区切りと改行は、中身）。最後の改行の後は、行とみなさない。 */
export function parseTable(text: string, separator: string): Cell[][] {
  const rows: Cell[][] = [];
  let row: Cell[] = [];
  let at = 0;
  while (at < text.length || row.length) {
    const from = at;
    let value = '';
    if (text[at] === '"') {
      for (at++; at < text.length; ) {
        const end = text.indexOf('"', at);
        // 閉じていないものは、終わりまで
        value += text.slice(at, end < 0 ? undefined : end);
        at = end < 0 ? text.length : end + 1;
        if (text[at] !== '"') break;
        value += '"';
        at++;
      }
    }
    // " の外（閉じた後に、続きが書いてあることもある）
    const plain = at;
    while (at < text.length && text[at] !== separator && text[at] !== '\n') at++;
    const to = text[at - 1] === '\r' && text[at] === '\n' && at > plain ? at - 1 : at;
    row.push({ from, to, text: value + text.slice(plain, to) });
    if (text[at] === separator) {
      at++;
      // 区切りで終わる行の、最後の空のセル
      if (at < text.length) continue;
      row.push({ from: at, to: at, text: '' });
    }
    rows.push(row);
    row = [];
    at++;
  }
  return rows;
}

/** セルに書く形。要るときだけ " で囲む。 */
export const written = (value: string, separator: string): string => (value.includes(separator) || /["\r\n]|^\s|\s$/.test(value) ? `"${value.replaceAll('"', '""')}"` : value);

/** 1 つのセルを書き換える。行に足りない列なら、区切りを足す。 */
export function setCell(rows: Cell[][], row: number, column: number, value: string, separator: string): Change {
  const cells = rows[row];
  const cell = cells[column];
  if (cell) return { from: cell.from, to: cell.to, insert: written(value, separator) };
  const end = cells.at(-1)!.to;
  return { from: end, to: end, insert: separator.repeat(column - cells.length + 1) + written(value, separator) };
}

/** 空の行を、at 番目に足す。 */
export function addRow(text: string, rows: Cell[][], at: number, separator: string): Change {
  const empty = separator.repeat(Math.max(0, (rows[0]?.length ?? 1) - 1));
  if (at < rows.length) return { from: rows[at][0].from, to: rows[at][0].from, insert: `${empty}\n` };
  // 終わりに足す。最後の行に改行が無ければ、先に改行する
  return { from: text.length, to: text.length, insert: `${text && !text.endsWith('\n') ? '\n' : ''}${empty}\n` };
}

export function removeRow(text: string, rows: Cell[][], at: number): Change {
  const from = rows[at][0].from;
  const next = rows[at + 1]?.[0].from;
  // 最後の行は、前の改行ごと消す。元から、終わりに改行があれば残す
  if (next === undefined && at > 0 && !text.endsWith('\n')) return { from: text.lastIndexOf('\n', from), to: text.length, insert: '' };
  return { from, to: next ?? text.length, insert: '' };
}

/** 空の列を、at 番目に足す。 */
export const addColumn = (rows: Cell[][], at: number, separator: string): Change[] =>
  rows.map((cells) => {
    const end = cells.at(-1)!.to;
    if (at < cells.length) return { from: cells[at].from, to: cells[at].from, insert: separator };
    return { from: end, to: end, insert: separator.repeat(at - cells.length + 1) };
  });

export const removeColumn = (rows: Cell[][], at: number): Change[] =>
  rows.flatMap((cells) => {
    if (at >= cells.length) return [];
    // 区切りを 1 つ、一緒に消す
    if (at + 1 < cells.length) return [{ from: cells[at].from, to: cells[at + 1].from, insert: '' }];
    return [{ from: at ? cells[at - 1].to : cells[at].from, to: cells[at].to, insert: '' }];
  });

/** 前から順に並んだ変更を、まとめて当てる。 */
export function applied(text: string, changes: Change[]): string {
  let [result, at] = ['', 0];
  for (const { from, to, insert } of changes) {
    result += text.slice(at, from) + insert;
    at = to;
  }
  return result + text.slice(at);
}

const order = new Intl.Collator(undefined, { numeric: true });
/** 見せる行の番号（1 行目の見出しは除く）。並べ替えと絞り込みは、見え方だけで、元の順は変えない。 */
export function shownRows(rows: Cell[][], filter: string, sort: { column: number; down: boolean } | null): number[] {
  const word = filter.trim().toLowerCase();
  const all = rows.map((_, i) => i).slice(1);
  const found = word ? all.filter((i) => rows[i].some(({ text }) => text.toLowerCase().includes(word))) : all;
  if (!sort) return found;
  const value = (i: number) => rows[i][sort.column]?.text ?? '';
  // 空のものは、どちらの向きでも後ろ
  return found.sort((a, b) => Number(!value(a)) - Number(!value(b)) || order.compare(value(a), value(b)) * (sort.down ? -1 : 1) || a - b);
}
