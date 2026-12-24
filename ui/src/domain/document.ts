import type { Message } from './translate.ts';

/** ファイルの形。画面では使わず、保存するときに渡して、元と同じ形に戻す */
export interface Format {
  /** 文字コードの名前（UTF-8・Shift_JIS など） */
  encoding: string;
  bom: boolean;
  crlf: boolean;
}

/** 直せない理由。binary は文字のファイルではない、outside は作業フォルダの外、denied は許可が無い、encoding は保存すると直していない所まで変わる */
export type Locked = 'binary' | 'large' | 'outside' | 'denied' | 'encoding';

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
}

/** CLI からは何でも渡せるので、形を確かめる。 */
export const fileData = (data: unknown): FileData | null => (typeof data === 'object' && data !== null && 'path' in data && typeof data.path === 'string' ? (data as FileData) : null);

/** パスの最後の名前 */
export const baseName = (path: string): string => path.slice(path.lastIndexOf('/') + 1);
/** 入っているフォルダ。一番上なら空 */
export const folderOf = (path: string): string => path.slice(0, Math.max(0, path.lastIndexOf('/')));

/** 失敗が、その種類か（core のエラーは Message で届く）。 */
export const isError = (e: unknown, key: string): e is Message => typeof e === 'object' && e !== null && 'key' in e && e.key === key;
