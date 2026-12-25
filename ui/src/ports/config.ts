import type { Config, ConfigChange, Importable, LoadedConfig, Variable } from '../domain/config.ts';
import type { Shortcut } from '../domain/shortcut.ts';

/** プロジェクトごとの環境変数。失敗したら Message で reject する。 */
export interface EnvironmentPort {
  list(project: number): Promise<Variable[]>;
  /** 足すか、変える */
  set(project: number, variable: Variable): Promise<void>;
  remove(project: number, name: string): Promise<void>;
  /** .env の中身を足す。同じ名前のものは、置き換える */
  take(project: number, text: string): Promise<void>;
  /** コマンドを動かし、値を取り出せるかを確かめる */
  check(project: number, name: string): Promise<void>;
}

/** 設定の保存先。 */
export interface ConfigPort {
  load(): Promise<LoadedConfig>;
  /** 渡した項目だけを変える。使える値に直した、設定の全部を返す。失敗したら Message で reject する */
  change(change: ConfigChange): Promise<Config>;
  /** このプロジェクトだけの値にする。key は、標準の項目（`worktree.base`・`browser.profile` など）か、プロジェクトごとにだけ決めるもの（`editor.format`）。null なら、全体の設定に戻す。失敗したら Message で reject する */
  setOwn(project: number, key: string, value: string | number | boolean | null): Promise<void>;
  /** ショートカットを付けられる操作の全部。メニューの順で、後ろに、有効なプラグインのコマンド */
  shortcuts(): Promise<Shortcut[]>;
  /** キーを変える。空なら外し、null なら標準に戻す。使えないか、ほかの操作に付いていれば Message で reject する */
  setShortcut(id: string, keys: string | null): Promise<void>;
  /** 窓の背景にする画像を選んでもらい、設定に書く。変えた後の設定と、画像の URL を返す。選ばずに閉じたら null。使えない画像なら Message で reject する */
  chooseBackground(): Promise<[config: Config, url: string] | null>;
  /** 窓の背景にする画像の URL。選んでいなければ null。読めなければ Message で reject する */
  background(): Promise<string | null>;
  /** ほかのターミナルの設定から取り込めるもの */
  importable(): Promise<Importable[]>;
  /** ほかのターミナルの設定を取り込む。変わったことは、外からの変更として届く。失敗したら Message で reject する */
  import(app: string): Promise<void>;
  /** 設定ファイルを、文字を編集するアプリで開く。失敗したら Message で reject する */
  open(): Promise<void>;
}
