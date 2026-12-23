import type { Config, ConfigChange, LoadedConfig } from '../domain/config.ts';

/** 設定の保存先。 */
export interface ConfigPort {
  load(): Promise<LoadedConfig>;
  /** 渡した項目だけを変える。使える値に直した、設定の全部を返す。失敗したら Message で reject する */
  change(change: ConfigChange): Promise<Config>;
  /** 設定ファイルを、文字を編集するアプリで開く。失敗したら Message で reject する */
  open(): Promise<void>;
}
