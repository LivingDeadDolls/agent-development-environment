/** 合った文字の範囲（始まりと、終わりの次） */
export type Mark = [from: number, to: number];

/** 名前で見つけたファイル。text は、作業フォルダから見たパス */
export interface FoundFile {
  text: string;
  /** git が無視している */
  ignored: boolean;
  marks: Mark[];
}

/** 名前で見つけた、関数や型など。marks は name の中 */
export interface FoundSymbol {
  path: string;
  name: string;
  kind: 'function' | 'type' | 'value';
  line: number;
  column: number;
  marks: Mark[];
}

/** 中身の探し方 */
export interface SearchQuery {
  text: string;
  /** 大文字と小文字を区別する */
  exact: boolean;
  word: boolean;
  regex: boolean;
  /** 探すファイルと、除くファイル。, で区切る。空なら決めない */
  include: string;
  exclude: string;
  /** 探すフォルダ。空なら全部 */
  folder: string;
  /** git が無視しているものも探す */
  ignored: boolean;
}

/** 合った行。長い行の text は、合った所の周りだけ */
export interface Hit {
  line: number;
  column: number;
  text: string;
  marks: Mark[];
}
/** ファイル 1 つの分 */
export interface Hits {
  path: string;
  hits: Hit[];
}

/** 名前の後ろに書いた、行と桁（`a.rs:12:3`）を分ける。無ければ 0。 */
export function splitPlace(query: string): { name: string; line: number; column: number } {
  const [, name, line, column] = /^(.*?)(?::(\d+)?(?::(\d+)?)?)?$/s.exec(query)!;
  return { name, line: Number(line ?? 0), column: Number(column ?? 0) };
}

/** 合った所と、そうでない所に分ける。shift は、marks が数え始める所（パスの中の名前だけを出すとき）。 */
export function pieces(text: string, marks: Mark[], shift = 0): { text: string; hit: boolean }[] {
  const all: { text: string; hit: boolean }[] = [];
  let at = 0;
  const add = (to: number, hit: boolean) => {
    if (to > at) all.push({ text: text.slice(at, to), hit });
    at = Math.max(at, to);
  };
  for (const [from, to] of marks) {
    add(Math.min(text.length, from - shift), false);
    add(Math.min(text.length, to - shift), true);
  }
  add(text.length, false);
  return all;
}

/** 中身の検索の結果の 1 行。names は「名前が合ったファイル」の見出し、name はその 1 つ、file は中身が合ったファイル、hit は合った行 */
export type ResultRow = { kind: 'names' | 'file'; path: string; count: number; open: boolean } | { kind: 'name'; path: string } | { kind: 'hit'; path: string; hit: Hit };

/** 結果を、見える順の行にする。closed は、閉じているもの（ファイルのパスか、空なら「名前が合ったファイル」）。 */
export function resultRows(names: string[], files: Hits[], closed: ReadonlySet<string>): ResultRow[] {
  const rows: ResultRow[] = [];
  if (names.length) {
    const open = !closed.has('');
    rows.push({ kind: 'names', path: '', count: names.length, open });
    if (open) rows.push(...names.map((path) => ({ kind: 'name' as const, path })));
  }
  for (const { path, hits } of files) {
    const open = !closed.has(path);
    rows.push({ kind: 'file', path, count: hits.length, open });
    if (open) for (const hit of hits) rows.push({ kind: 'hit', path, hit });
  }
  return rows;
}
