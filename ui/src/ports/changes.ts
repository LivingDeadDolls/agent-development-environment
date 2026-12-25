import type { Branch, ChangeAct, ChangedFile, Changes, Commit, Conflict, Discarded, Inside } from '../domain/changes.ts';
import type { History } from '../domain/history.ts';
import type { Listing, Patch, Picture, Point, Scope } from '../domain/patch.ts';

/** タスクの作業フォルダの変更（ソース管理）。失敗したら Message で reject する。 */
export interface ChangesPort {
  /** 作業フォルダの中のリポジトリ（作業フォルダからのパス）と、見ているもの。作業フォルダがリポジトリの中なら、空 */
  inside(task: number): Promise<Inside>;
  /** 見るリポジトリを選ぶ。ほかの口は、選んだものについて答える */
  choose(task: number, path: string): Promise<void>;
  /** 今の様子。git で管理していなければ null */
  read(task: number): Promise<Changes | null>;
  /** scope で違うファイル */
  files(task: number, scope: Scope): Promise<Listing>;
  /** ファイルごとの差分（files の順）。from と to は、files() の返したもの。spaces が false なら、空白だけの違いを除く。読めないものは null */
  patches(task: number, from: Point, to: Point, files: ChangedFile[], spaces: boolean): Promise<(Patch | null)[]>;
  /** 片方の側の、中身の全部。文字のファイルでないか、大きすぎれば null */
  text(task: number, at: Point, path: string): Promise<string | null>;
  /** 片方の側の、画像。使えないものなら null */
  image(task: number, at: Point, path: string): Promise<Picture | null>;
  /** ぶつかったファイルの、まだ決めていない所。1 か所ずつは決められないもの（片方が消したなど）なら null */
  conflicts(task: number, path: string): Promise<Conflict[] | null>;
  branches(task: number): Promise<Branch[]>;
  /** to までのコミットのうち、from に入っていないもの（from が null なら全部）。新しいものから 100 件まで */
  commits(task: number, from: string | null, to: string): Promise<Commit[]>;
  /** 今いる所と、push する先と、起点のブランチまでの履歴。all なら、どのブランチとタグまでも。新しいものから most 件 */
  history(task: number, all: boolean, most: number): Promise<History>;
  /** リモートの新しいものを、裏で取ってくる。設定で選んでいないか、取ってきたばかりなら、何もしない */
  fetchBehind(task: number): Promise<void>;
  /** コミットのメッセージの全部。commit は、番号か HEAD */
  message(task: number, commit: string): Promise<string>;
  /** 破棄した変更の控え。新しいものから */
  discarded(task: number): Promise<Discarded[]>;
  /** 頼まれたことをする。commit はコミットの番号、discard は控えの番号を返す。フックや通信で、長くかかることがある */
  act(task: number, act: ChangeAct): Promise<string | null>;
  /** ステージした分（無ければ全部）のコミットメッセージを、プラグインに書いてもらう */
  write(task: number): Promise<string>;
  /** title から付けた、まだ無いブランチの名前。プラグインに付けてもらうので、10 秒ほどかかることがある */
  branchName(task: number, title: string): Promise<string>;
  /** 動いている act と write を、途中でやめる。どちらも、error-change-stopped で失敗する */
  stop(task: number): Promise<void>;
  /** git で管理し始める */
  start(task: number): Promise<void>;
  /** 差分のタブを出す。もうあれば、そのタブを使う */
  show(task: number, scope: Scope, path: string | null): Promise<void>;
  /** 履歴のタブを出す。もうあれば、そのタブを使う */
  showHistory(task: number): Promise<void>;
}
