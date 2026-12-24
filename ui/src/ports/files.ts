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
  /** 既定のアプリで開く */
  openOutside(task: number, path: string): Promise<void>;
  /** Finder で場所を示す */
  reveal(task: number, path: string): Promise<void>;
}
