import type { Blame, Document, Draft, Format } from '../domain/document.ts';
import type { Listing, Marks } from '../domain/files.ts';
import type { ArchiveEntry, DataRows, DataTable } from '../domain/view.ts';

/** タスクの作業フォルダの中のファイル。パスは、作業フォルダから見たもの。失敗したら Message で reject する。 */
export interface FilesPort {
  /** 作業フォルダの絶対パス */
  folder(task: number): Promise<string>;
  /** フォルダの中身（folders の順。空の名前は作業フォルダそのもの）。もう無いか、読めないフォルダは null */
  list(task: number, folders: string[]): Promise<(Listing | null)[]>;
  /** git から見て変わったもの。git で管理していなければ空 */
  marks(task: number): Promise<Marks>;
  /** 中で変わったもののパスを受け取る（多すぎれば null、git の状態が変わったら .git）。受け取れるのは 1 つだけで、次に呼ぶと入れ替わる。返した口で外す */
  watch(task: number, act: (paths: string[] | null) => void): () => void;
  /** タブに開く。もう開いていれば、そのタブを使う。preview なら、次に開いたものと入れ替わる仮のタブにする。line と column は、見せる所（1 から。0 なら決めない）、changes は、前のコミットから変わった所を見せるか */
  show(task: number, path: string, place: { line: number; column: number; changes?: boolean }, preview: boolean): Promise<void>;
  /** 仮のタブを、残すタブにする */
  keep(task: number, path: string): Promise<void>;
  read(task: number, path: string): Promise<Document>;
  /** 前のコミットの中身。まだコミットしていないファイルなら空 */
  committed(task: number, path: string): Promise<string>;
  /** 保存し、新しい版を返す。base は直し始めたときの版で、外で書き換えられていれば error-file-changed、消されていれば error-file-missing。null なら、新しいファイルを作る */
  save(task: number, path: string, text: string, format: Format, base: string | null): Promise<string>;
  /** 保存した後に、プロジェクトで決めた道具で整える。version は、保存したときの版。整えたら、読み直したもの。その種類の道具を決めていないか、もう書き換えられていれば null */
  tidy(task: number, path: string, version: string): Promise<Document | null>;
  /** line 行目（1 から）を、最後に変えたコミット。git で管理していないか、まだコミットしていない行なら null */
  blame(task: number, path: string, line: number): Promise<Blame | null>;
  /** 保存していない直しのあるファイル */
  draftPaths(task: number): Promise<string[]>;
  draft(task: number, path: string): Promise<Draft | null>;
  /** 直しを書き留める。null なら、捨てる */
  keepDraft(task: number, path: string, draft: Draft | null): Promise<void>;
  /** ペインのうち、閉じると直しが失われるファイル。dirty は、画面で直しているもの（書き留められていないことがある） */
  unsaved(task: number, panes: number[], dirty: string[]): Promise<string[]>;
  /** 空のファイルかフォルダを作る。途中のフォルダも作る */
  create(task: number, path: string, folder: boolean): Promise<void>;
  /** 中身のある新しいファイルを作る（貼り付けた画像など）。途中のフォルダも作る。もうあれば error-file-taken */
  add(task: number, path: string, bytes: Uint8Array): Promise<void>;
  /** 名前か場所を変える。見せているタブも付いてくる */
  rename(task: number, from: string, to: string): Promise<void>;
  /** folder（空なら作業フォルダそのもの）の中へ動かし、動かした後のパスを返す */
  shift(task: number, paths: string[], folder: string): Promise<string[]>;
  /** folder の中へ写し、写した先のパスを返す。paths は、外のもの（絶対パス）でもよい */
  copy(task: number, paths: string[], folder: string): Promise<string[]>;
  /** ごみ箱に入れる */
  trash(task: number, paths: string[]): Promise<void>;
  /** 作る・動かす・写す・消すのうち、最後にしたことを、元に戻す。戻すものが無ければ false */
  undo(task: number): Promise<boolean>;
  /** 中に書かれた、関数や型などの名前。path は、言語を見分けるのに使うだけ */
  symbols(path: string, text: string): Promise<{ name: string; kind: 'function' | 'type' | 'value'; line: number; column: number }[]>;
  /** 中身の全部（フォントなど、画面が自分で読むもの） */
  bytes(task: number, path: string): Promise<ArrayBuffer>;
  /** HTML のページに、外（CDN など）の読み込みを許す（アプリを終えるまで）。allow でなければ、聞くだけ。許しているかを返す */
  online(task: number, path: string, allow: boolean): Promise<boolean>;
  /** 大きい文字のファイルの、from（0 から）からの行。count は、全部の行の数 */
  lines(task: number, path: string, from: number, count: number): Promise<{ lines: string[]; count: number }>;
  /** ZIP の中のもの。more は、入れきれなかった数。中のものは、`a.zip!/中のパス` として、ほかのファイルと同じように読める */
  archive(task: number, path: string): Promise<{ entries: ArchiveEntry[]; more: number }>;
  /** パスワードの付いた ZIP の中を、読めるようにする。name は、合っているかを確かめるもの。違えば error-view-password */
  unlock(task: number, path: string, name: string, password: string): Promise<void>;
  /** EPUB の章（読む順。中のパス） */
  chapters(task: number, path: string): Promise<string[]>;
  /** SQLite の表とビュー */
  tables(task: number, path: string): Promise<DataTable[]>;
  /** SQLite の表の、from（0 から）からの行 */
  rows(task: number, path: string, table: string, from: number, count: number): Promise<DataRows>;
  /** Word や Excel などの文書を、見せられる形に作り直す。plain は、中に動くものの無い種類（PDF など） */
  convert(task: number, path: string): Promise<{ url: string; plain: boolean }>;
  /** 画像を、クリップボードに入れる */
  copyImage(task: number, path: string): Promise<void>;
  /** 画面で描いた画像（PNG）を、クリップボードに入れる */
  copyPicture(png: Uint8Array): Promise<void>;
  /** 外のページを、既定のブラウザーで開く */
  openLink(url: string): Promise<void>;
  /** 既定のアプリで開く */
  openOutside(task: number, path: string): Promise<void>;
  /** Finder で場所を示す */
  reveal(task: number, path: string): Promise<void>;
}
