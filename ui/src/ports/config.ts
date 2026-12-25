import type { Config, ConfigChange, LoadedConfig } from '../domain/config.ts';
import type { Shortcut } from '../domain/shortcut.ts';

/** 設定の保存先。 */
export interface ConfigPort {
  load(): Promise<LoadedConfig>;
  /** 渡した項目だけを変える。使える値に直した、設定の全部を返す。失敗したら Message で reject する */
  change(change: ConfigChange): Promise<Config>;
  /** プロジェクトだけの値を変える。null か空の editor.format なら、決めていないことにする（全体の値があれば、それと同じ）。失敗したら Message で reject する */
  setOwn(project: number, key: 'editor.format' | 'browser.profile' | 'browser.automation', value: string | boolean | null): Promise<void>;
  /** ショートカットを付けられる操作の全部。メニューの順で、後ろに、有効なプラグインのコマンド */
  shortcuts(): Promise<Shortcut[]>;
  /** キーを変える。空なら外し、null なら標準に戻す。使えないか、ほかの操作に付いていれば Message で reject する */
  setShortcut(id: string, keys: string | null): Promise<void>;
  /** 窓の背景にする画像を選んでもらい、設定に書く。変えた後の設定と、画像の URL を返す。選ばずに閉じたら null。使えない画像なら Message で reject する */
  chooseBackground(): Promise<[config: Config, url: string] | null>;
  /** 窓の背景にする画像の URL。選んでいなければ null。読めなければ Message で reject する */
  background(): Promise<string | null>;
  /** 設定ファイルを、文字を編集するアプリで開く。失敗したら Message で reject する */
  open(): Promise<void>;
}
