import type { Project } from '../domain/workspace.ts';

/** プロジェクトにするフォルダを、選ぶ・作る・取ってくる。失敗したら Message で reject する。 */
export interface ProjectsPort {
  /** フォルダを選んでもらう。選ばずに閉じたら null */
  choose(): Promise<string | null>;
  /** 一覧に足す。もうあれば、その項目を返す。フォルダでなければ reject する */
  add(folder: string): Promise<Project>;
  /** 中にあるリポジトリ。folder がリポジトリの中なら、空 */
  inside(folder: string): Promise<string[]>;
  /** 新しいプロジェクトを置く所の、初めの候補 */
  usualPlace(): Promise<string>;
  /** place の中に新しいフォルダを作り、一覧に足す。repository なら、Git のリポジトリにする */
  create(place: string, name: string, repository: boolean): Promise<Project>;
  /** url のリポジトリを place の中に取ってくるときの、フォルダ。name が空なら、リポジトリの名前。使えなければ reject する */
  target(url: string, place: string, name: string): Promise<string>;
  /** 取ってきて、一覧に足す。長くかかる。tell には、済んだ割合（%）が届く。id は、やめるときの番号（頼む側が決める） */
  clone(id: number, url: string, folder: string, tell: (percent: number) => void): Promise<Project>;
  /** 取ってくるのをやめる。clone は、error-clone-stopped で reject する */
  cancel(id: number): Promise<void>;
}
