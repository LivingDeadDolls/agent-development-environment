import type { Document, Draft, Format } from '../domain/document.ts';
import type { Listing, Marks } from '../domain/files.ts';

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
  /** タブに開く。もう開いていれば、そのタブを使う。preview なら、次に開いたものと入れ替わる仮のタブにする。line と column は、見せる所（1 から。0 なら決めない） */
  show(task: number, path: string, place: { line: number; column: number }, preview: boolean): Promise<void>;
  /** 仮のタブを、残すタブにする */
  keep(task: number, path: string): Promise<void>;
  read(task: number, path: string): Promise<Document>;
  /** 保存し、新しい版を返す。base は直し始めたときの版で、外で書き換えられていれば error-file-changed、消されていれば error-file-missing。null なら、新しいファイルを作る */
  save(task: number, path: string, text: string, format: Format, base: string | null): Promise<string>;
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
