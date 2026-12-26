import type { FilesConfig } from './config.ts';

/** フォルダの中の 1 つ。パスは、作業フォルダから見たもの（区切りは /） */
export interface Entry {
  path: string;
  /** 出す名前。中身がフォルダ 1 つだけのフォルダは、その先とつながっている（src/main/java） */
  name: string;
  folder: boolean;
  /** ほかの所を指すリンク */
  link: boolean;
  /** git が無視している */
  ignored: boolean;
}

/** フォルダ 1 つの中身 */
export interface Listing {
  entries: Entry[];
  /** 多すぎて、入っていない数 */
  more: number;
}

/** git から見た状態 */
export type Mark = 'added' | 'changed' | 'conflicted';
/** パス → 状態。変わったものが入っているフォルダの分もある。末尾が / のものは、中がまるごと新しいフォルダ */
export type Marks = Record<string, Mark>;

/** constructor などもファイル名になる。辞書自身にあるものだけを見る。 */
export const atPath = <T>(values: Record<string, T>, path: string): T | undefined => Object.hasOwn(values, path) ? values[path] : undefined;

/** 木の 1 行 */
export interface Row extends Entry {
  /** 何段目か（0 から） */
  depth: number;
  open: boolean;
  mark: Mark | null;
  /** このフォルダに入りきらなかった数。これがある行は、ファイルではなく「ほかに N 件」 */
  more?: number;
}

const names = new Intl.Collator(undefined, { numeric: true });
/** フォルダが先。名前の中の数字は、大きさの順（9 の次が 10） */
export const inOrder = (a: Entry, b: Entry): number => Number(b.folder) - Number(a.folder) || names.compare(a.name, b.name);

/** 名前の中の、改行などの見えない文字を、見える印にする（行が崩れたり、別の名前に見えたりしないように）。 */
export const shownName = (name: string): string => name.replace(/[\p{Cc}\p{Zl}\p{Zp}\u061c\u200e\u200f\u202a-\u202e\u2066-\u2069]/gu, (c) => (c < ' ' ? String.fromCharCode(0x2400 + c.charCodeAt(0)) : '\ufffd'));

/** path が folder の中か、folder そのものか。空の folder には、全部が入る。 */
export const isWithin = (path: string, folder: string): boolean => !folder || path === folder || path.startsWith(`${folder}/`);

/** パスの途中のフォルダの全部。`a/b/c` なら `a` と `a/b` */
export const foldersAbove = (path: string): string[] => path.split('/').slice(0, -1).map((_, i, parts) => parts.slice(0, i + 1).join('/'));

/** 名前の書き方をそろえる。macOS のディスクの名前は、濁点が分かれていることがあり（か + ゛）、git は分けずに返す */
const same = (path: string): string => path.normalize('NFC');
export const sameNames = (marks: Marks): Marks => Object.fromEntries(Object.entries(marks).map(([path, mark]) => [same(path), mark]));

/** 1 行につながったフォルダの途中から、まるごと新しくなっているか。 */
function addedBetween(marks: Marks, parent: string, path: string): boolean {
  for (let i = path.indexOf('/', parent.length + 1); i >= 0; i = path.indexOf('/', i + 1)) {
    if (path.slice(0, i + 1) in marks) return true;
  }
  return false;
}

/** パスのうち、ほかのパスのフォルダに入っていないもの。フォルダと、その中のものを一緒に動かすと、中のものは 2 度目に見つからない */
export const outermost = (paths: readonly string[]): string[] => {
  const all = new Set(paths);
  return paths.filter((path) => !foldersAbove(path).some((folder) => all.has(folder)));
};

/** 開いているフォルダの中身を、見える順の行にする。lists は、フォルダ → 中身（並べてあるもの）で、まだ読んでいないものは、閉じて見せる。空の名前が、一番上。marks は sameNames でそろえたもの。 */
export function rowsOf(lists: Record<string, Listing | undefined>, open: ReadonlySet<string>, marks: Marks, { hidden, ignored: others }: FilesConfig = { hidden: true, ignored: true }): Row[] {
  const rows: Row[] = [];
  /** まるごと無視されているか、まるごと新しいか（末尾が / の印）は、中の行に引き継ぐ。 */
  const visit = (folder: string, depth: number, ignored: boolean, inherited: boolean) => {
    const list = atPath(lists, folder);
    const parent = same(folder);
    const allAdded = inherited || `${parent}/` in marks;
    for (const entry of list?.entries ?? []) {
      if ((!hidden && /(^|\/)\./.test(entry.name)) || (!others && entry.ignored)) continue;
      const path = same(entry.path);
      const direct = atPath(marks, path);
      const expanded = entry.folder && open.has(entry.path) && !!atPath(lists, entry.path);
      // 開いた行は、自分の印があっても子に引き継ぐ分を調べる。
      const added = allAdded || (entry.folder && (!direct || expanded) && addedBetween(marks, parent, path));
      const row = { ...entry, depth, open: expanded, ignored: ignored || entry.ignored, mark: direct ?? (added ? 'added' : null) };
      rows.push(row);
      if (expanded) visit(entry.path, depth + 1, row.ignored, added);
    }
    if (list?.more) rows.push({ path: `${folder}/`, name: '', folder: false, link: false, ignored, depth, open: false, mark: null, more: list.more });
  };
  visit('', 0, false, false);
  return rows;
}
