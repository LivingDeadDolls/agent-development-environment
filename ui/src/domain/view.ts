import { below } from './files.ts';

/** 文字を直す画面のほかの、ファイルの見せ方 */
export type Viewer = 'image' | 'media' | 'pdf' | 'page' | 'markdown' | 'table' | 'diagram' | 'notebook' | 'font' | 'office' | 'rtf' | 'archive' | 'book' | 'database' | 'long';
/** 見た目のまま書く（Markdown だけ）・元の文字を直す・横に並べる・見た目 */
export type Mode = 'rich' | 'source' | 'both' | 'view';

/** 見せ方 → 拡張子 */
const EXTENSIONS: Record<Exclude<Viewer, 'long'>, string> = {
  image: 'png jpg jpeg jfif gif webp avif heic heif bmp ico icns tif tiff jxl svg',
  media: 'mp4 m4v mov webm mkv mp3 m4a aac wav aif aiff flac ogg oga opus',
  pdf: 'pdf',
  page: 'html htm xhtml',
  markdown: 'md markdown mdx',
  table: 'csv tsv',
  diagram: 'mmd mermaid',
  notebook: 'ipynb',
  font: 'ttf otf woff woff2',
  office: 'docx doc docm odt xlsx xls xlsm pptx ppt pptm pages numbers key',
  rtf: 'rtf',
  archive: 'zip jar war apk aar ipa whl vsix xpi crx nupkg cbz',
  book: 'epub',
  database: 'db db3 sqlite sqlite3',
};
const viewers = new Map(Object.entries(EXTENSIONS).flatMap(([viewer, names]) => names.split(' ').map((name) => [name, viewer as Viewer])));

/** 小さな文字にした拡張子。無ければ空 */
export const extensionOf = (path: string): string => /[^/]\.([^./]+)$/.exec(path)?.[1].toLowerCase() ?? '';
/** 中の文字を読んで見せるもの。大きすぎると、文字が渡されない */
const TEXTS: (Viewer | null)[] = [null, 'markdown', 'table', 'diagram', 'notebook'];
/** 無ければ、文字を直す画面だけ。large は、大きすぎて、中の文字がまとめて渡されないもの */
export function viewerOf(path: string, large = false): Viewer | null {
  const viewer = viewers.get(extensionOf(path)) ?? null;
  return large && TEXTS.includes(viewer) ? 'long' : viewer;
}

/** 音だけのもの。絵の枠は要らない */
export const isSound = (path: string): boolean => 'mp3 m4a aac wav aif aiff flac ogg oga opus'.split(' ').includes(extensionOf(path));

/** 文字のファイルで選べる見せ方。1 つ目が、初めの見せ方 */
const MODES: Partial<Record<Viewer, Mode[]>> = {
  image: ['view', 'both', 'source'],
  // 中が文字だけのもの
  pdf: ['view', 'source'],
  rtf: ['view', 'source'],
  page: ['source', 'both', 'view'],
  markdown: ['rich', 'source', 'both', 'view'],
  table: ['view', 'source'],
  diagram: ['both', 'source', 'view'],
  notebook: ['view', 'source'],
};
/** 選べる見せ方。1 つ目が、初めの見せ方（Markdown は、設定で選べる）。文字のファイルでなければ、見た目だけ */
export const modesOf = (viewer: Viewer | null, text: boolean): Mode[] => (!viewer ? ['source'] : text ? (MODES[viewer] ?? ['source']) : ['view']);

/** ファイルをそのまま見せるときの URL（配るのは apps/desktop/src/work.rs）。外のファイル（絶対パス）は `//` から始まる。version が替わると、読み直す */
export const viewUrl = (task: number, path: string, version: string): string => `work://${task}/${path.split('/').map(encodeURIComponent).join('/')}?v=${encodeURIComponent(version)}`;

/**
 * 会話に書かれた場所（href）が、そのまま見せられる画像なら、その URL とパス。外のもの（https など）は、読むだけで相手に伝わるので、見せない。
 * 作業フォルダの外のファイルは、URL を作っても、配る側が断る。
 */
export function shownAt(task: number, href: string): { url: string; path: string } | null {
  if (/^data:image\/(?:png|jpeg|gif|webp);base64,[\w+/=]+$/.test(href)) return { url: href, path: '' };
  let path: string;
  try {
    path = decodeURIComponent(href.replace(/^file:\/\/(?:localhost)?(?=\/)/, '').replace(/[?#].*$/, ''));
  } catch {
    return null;
  }
  if (/^[a-z][a-z\d+.-]*:|^\/\/|^~/i.test(path)) return null;
  const own = path.startsWith('/') ? path : below('', path);
  // shortcut: 後から書き換えられたファイルは、今の中身が出る。前の中身が要るようになったら、届いたときに写しておく
  return own && viewerOf(path) === 'image' ? { url: viewUrl(task, own, ''), path: own } : null;
}

/** ZIP の中のものを指すパス（core の contents.rs が読む） */
export const inside = (archive: string, name: string): string => `${archive}!/${name}`;

/** ZIP の中の 1 つ */
export interface ArchiveEntry {
  name: string;
  folder: boolean;
  /** 展開した後のバイト数 */
  size: number;
  /** パスワードが要る */
  locked: boolean;
}

/** SQLite の表か、ビュー */
export interface DataTable {
  name: string;
  view: boolean;
}
/** SQLite の、続いた行。値は、文字か、NULL か、大きさだけのもの */
export interface DataRows {
  columns: string[];
  rows: (string | null | { bytes: number })[][];
  /** 列の、本当の数。多すぎると、columns には全部は入らない */
  width: number;
}

/** 「1.2 MB」のように書く */
export function byteSize(bytes: number): string {
  const units = ['B', 'KB', 'MB', 'GB'];
  const step = Math.min(units.length - 1, Math.floor(Math.log2(Math.max(1, bytes)) / 10));
  const value = bytes / 1024 ** step;
  return `${step && value < 10 ? value.toFixed(1) : Math.round(value)} ${units[step]}`;
}

/** 縦に描ける高さ（px）。WebKit は、3300 万ほどを越えると、正しく描かない */
const TALLEST = 15_000_000;

/** 同じ高さの行がとても多いときの、スクロールの場所と行（0 から）の対応。高くなりすぎるなら、縮めて対応させる。size は、見えている高さ。 */
export function longPlace(count: number, row: number, size: number) {
  const all = count * row;
  const height = Math.min(TALLEST, all);
  const short = all > TALLEST;
  /** 1px 送るごとの、行の数 */
  const step = short ? (all - size) / row / (height - size) : 1 / row;
  const first = (top: number) => Math.max(0, Math.floor(top * step));
  return { height, first, top: (line: number) => Math.max(0, line / step), shift: (top: number) => (short ? top : first(top) * row) };
}
