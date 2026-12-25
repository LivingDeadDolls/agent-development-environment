import type { Message } from './translate.ts';

/** ファイルの形。画面では使わず、保存するときに渡して、元と同じ形に戻す */
export interface Format {
  /** 文字コードの名前（UTF-8・Shift_JIS など） */
  encoding: string;
  bom: boolean;
  crlf: boolean;
}

/** 直せない理由。binary は文字のファイルではない、outside は作業フォルダの外、packed は ZIP の中、denied は許可が無い、encoding は保存すると直していない所まで変わる */
export type Locked = 'binary' | 'large' | 'outside' | 'packed' | 'denied' | 'encoding';

/** 開いたファイル */
export interface Document {
  /** 文字のファイルでないか、大きすぎれば null */
  text: string | null;
  format: Format | null;
  /** 中身の版。保存するときに渡す */
  version: string;
  /** バイト数 */
  size: number;
  locked: Locked | null;
}

/** 保存していない直し。アプリを開き直しても残る */
export interface Draft {
  path: string;
  text: string;
  format: Format;
  /** 直し始めたときの、ファイルの版 */
  version: string;
}

/** ファイルを見せるペインの data */
export interface FileData {
  /** 作業フォルダから見たパス。外のファイルなら、絶対パス */
  path: string;
  /** 見せる行と桁（1 から。0 か無ければ、決めない）。turn が変わるたびに、そこへ動く */
  line?: number;
  column?: number;
  turn?: number;
  /** 仮のタブ。次に開いたファイルと入れ替わる */
  preview?: boolean;
  /** 前のコミットから変わった所を見せる */
  changes?: boolean;
  /** 選んだ見せ方。無ければ、種類ごとの初めの見せ方（view.ts の modesOf） */
  mode?: string;
  /** 見ていた所。書き方は、見せる画面が決める */
  place?: string;
}

/** CLI からは何でも渡せるので、形を確かめる。 */
export const fileData = (data: unknown): FileData | null => (typeof data === 'object' && data !== null && 'path' in data && typeof data.path === 'string' ? (data as FileData) : null);

/** パスの最後の名前 */
export const baseName = (path: string): string => path.slice(path.lastIndexOf('/') + 1);
/** 入っているフォルダ。一番上なら空 */
export const folderOf = (path: string): string => path.slice(0, Math.max(0, path.lastIndexOf('/')));

/** 作業フォルダの中の、ふつうのファイルか。外のもの（絶対パス）と、ZIP の中のものは違う */
export const isInside = (path: string): boolean => !path.startsWith('/') && !path.includes('!/');

/** エージェントに渡す文の中で、出力などの、指示ではない文字を囲む。中に ``` があれば、それより長い囲みにする */
export function fenced(text: string): string {
  const fence = '`'.repeat(Math.max(3, ...[...text.matchAll(/`{3,}/g)].map(([marks]) => marks.length + 1)));
  return `${fence}\n${text}\n${fence}`;
}

/** 文字を、場所つきにする。エージェントに貼ると、どこのことかが伝わる */
export const withPlace = (path: string, from: number, to: number, text: string): string => `${path}:${from}${to > from ? `-${to}` : ''}\n${fenced(text)}\n`;

/** 行を、最後に変えたコミット */
export interface Blame {
  commit: string;
  author: string;
  /** 書かれた時刻（1970 年からの秒） */
  time: number;
  /** コミットメッセージの 1 行目 */
  summary: string;
}

/** 失敗が、その種類か（core のエラーは Message で届く）。 */
export const isError = (e: unknown, key: string): e is Message => typeof e === 'object' && e !== null && 'key' in e && e.key === key;

/** 前の中身を次の中身にする、いちばん小さい 1 つの変更。同じなら null。見ている所とカーソルを、動かさないため。 */
export function smallestChange(before: string, after: string): { from: number; to: number; insert: string } | null {
  if (before === after) return null;
  const least = Math.min(before.length, after.length);
  let start = 0;
  while (start < least && before[start] === after[start]) start++;
  let end = 0;
  while (end < least - start && before[before.length - 1 - end] === after[after.length - 1 - end]) end++;
  return { from: start, to: before.length - end, insert: after.slice(start, after.length - end) };
}

/** そのファイルの、1 段の字下げ。行の頭の空白から決める。無ければ、空白 2 つ */
export function indentOf(text: string): string {
  const steps = new Map<string, number>();
  let last = 0;
  for (const [, space] of text.slice(0, 50_000).matchAll(/^([ \t]*)\S/gm)) {
    // 前の行からの増えた分が、1 段
    const step = space.startsWith('\t') ? '\t' : space.length - last > 1 ? ' '.repeat(Math.min(8, space.length - last)) : null;
    if (step) steps.set(step, (steps.get(step) ?? 0) + 1);
    last = space.length;
  }
  return [...steps].sort(([, a], [, b]) => b - a)[0]?.[0] ?? '  ';
}

/** 直した後（after）の line 行目（1 から）は、直す前（before）の何行目か。直した所なら null。いくつもの所を直していれば、その間も、直した所とみなす。 */
export function lineBefore(before: string, after: string, line: number): number | null {
  const change = smallestChange(before, after);
  if (!change) return line;
  const ends = (text: string) => text.split('\n').length - 1;
  const first = ends(after.slice(0, change.from)) + 1;
  const [removed, added] = [ends(before.slice(change.from, change.to)), ends(change.insert)];
  if (line < first) return line;
  return line > first + added ? line - added + removed : null;
}
