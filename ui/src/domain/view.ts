/** 文字を直す画面のほかの、ファイルの見せ方 */
export type Viewer = 'image' | 'media' | 'pdf' | 'page' | 'markdown' | 'table' | 'diagram' | 'notebook' | 'font' | 'office';
/** 見た目のまま書く（Markdown だけ）・元の文字を直す・横に並べる・見た目 */
export type Mode = 'rich' | 'source' | 'both' | 'view';

/** 見せ方 → 拡張子 */
const EXTENSIONS: Record<Viewer, string> = {
  image: 'png jpg jpeg jfif gif webp avif heic heif bmp ico icns tif tiff jxl svg',
  media: 'mp4 m4v mov webm mkv mp3 m4a aac wav aif aiff flac ogg oga opus',
  pdf: 'pdf',
  page: 'html htm xhtml',
  markdown: 'md markdown mdx',
  table: 'csv tsv',
  diagram: 'mmd mermaid',
  notebook: 'ipynb',
  font: 'ttf otf woff woff2',
  office: 'docx doc docm rtf rtfd odt xlsx xls xlsm pptx ppt pptm pages numbers key',
};
const viewers = new Map(Object.entries(EXTENSIONS).flatMap(([viewer, names]) => names.split(' ').map((name) => [name, viewer as Viewer])));

/** 小さな文字にした拡張子。無ければ空 */
export const extensionOf = (path: string): string => /[^/]\.([^./]+)$/.exec(path)?.[1].toLowerCase() ?? '';
/** 無ければ、文字を直す画面だけ */
export const viewerOf = (path: string): Viewer | null => viewers.get(extensionOf(path)) ?? null;

/** 音だけのもの。絵の枠は要らない */
export const isSound = (path: string): boolean => 'mp3 m4a aac wav aif aiff flac ogg oga opus'.split(' ').includes(extensionOf(path));

/** 文字のファイルで選べる見せ方。1 つ目が、初めの見せ方 */
const MODES: Partial<Record<Viewer, Mode[]>> = {
  image: ['view', 'source'],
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
