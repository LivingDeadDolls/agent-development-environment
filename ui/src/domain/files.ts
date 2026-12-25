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

/** folder から見た path（`../` や `./` を含むことがある）を、作業フォルダから見たパスにする。外に出るなら null */
export function below(folder: string, path: string): string | null {
  const parts = folder ? folder.split('/') : [];
  for (const part of path.split('/')) {
    if (part === '..') {
      if (!parts.length) return null;
      parts.pop();
    } else if (part && part !== '.') parts.push(part);
  }
  return parts.join('/');
}

/** ファイルの中に書いてある場所（リンクや画像）を、作業フォルダから見たパスにする。folder は、そのファイルのフォルダ。外のもの（https: など）と、読めないものは null */
export function linkedPath(folder: string, source: string): string | null {
  if (!source || /^[a-z][a-z\d+.-]*:|^\/\/|^#/i.test(source)) return null;
  try {
    const path = decodeURIComponent(source.replace(/[?#].*$/, ''));
    return below(path.startsWith('/') ? '' : folder, path);
  } catch {
    // % の書き方が崩れている
    return null;
  }
}

/** パスの途中のフォルダの全部。`a/b/c` なら `a` と `a/b` */
export const foldersAbove = (path: string): string[] => path.split('/').slice(0, -1).map((_, i, parts) => parts.slice(0, i + 1).join('/'));

/** 名前の書き方をそろえる。macOS のディスクの名前は、濁点が分かれていることがあり（か + ゛）、git は分けずに返す */
const same = (path: string): string => path.normalize('NFC');
export const sameNames = (marks: Marks): Marks => Object.fromEntries(Object.entries(marks).map(([path, mark]) => [same(path), mark]));

/** marks は、sameNames でそろえたもの。中がまるごと新しいフォルダ（末尾が / ）の中のものは、1 つずつは入っていない。 */
function markOf(marks: Marks, path: string): Mark | null {
  const own = same(path);
  return marks[own] ?? (['', ...foldersAbove(own)].some((folder) => `${folder}/` in marks) ? 'added' : null);
}

/** パスのうち、ほかのパスのフォルダに入っていないもの。フォルダと、その中のものを一緒に動かすと、中のものは 2 度目に見つからない */
export const outermost = (paths: readonly string[]): string[] => {
  const all = new Set(paths);
  return paths.filter((path) => !foldersAbove(path).some((folder) => all.has(folder)));
};

/** 開いているフォルダの中身を、見える順の行にする。lists は、フォルダ → 中身（並べてあるもの）で、まだ読んでいないものは、閉じて見せる。空の名前が、一番上。 */
export function rowsOf(lists: Record<string, Listing | undefined>, open: ReadonlySet<string>, marks: Marks, { hidden, ignored: others }: FilesConfig = { hidden: true, ignored: true }): Row[] {
  const rows: Row[] = [];
  /** ignored は、入っているフォルダが、まるごと無視されていること */
  const visit = (folder: string, depth: number, ignored: boolean) => {
    const list = lists[folder];
    for (const entry of list?.entries ?? []) {
      if ((!hidden && /(^|\/)\./.test(entry.name)) || (!others && entry.ignored)) continue;
      const own = { ...entry, depth, open: entry.folder && open.has(entry.path) && !!lists[entry.path], ignored: ignored || entry.ignored, mark: markOf(marks, entry.path) };
      rows.push(own);
      if (own.open) visit(entry.path, depth + 1, own.ignored);
    }
    if (list?.more) rows.push({ path: `${folder}/`, name: '', folder: false, link: false, ignored, depth, open: false, mark: null, more: list.more });
  };
  visit('', 0, false);
  return rows;
}
