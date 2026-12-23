import type { Config, LoadedConfig } from '../domain/config.ts';

/** 設定の保存先。 */
export interface ConfigPort {
  load(): Promise<LoadedConfig>;
  /** 使える値に直したものを返す。失敗したら Message で reject する */
  save(config: Config): Promise<Config>;
  /** 設定ファイルを、文字を編集するアプリで開く。失敗したら Message で reject する */
  open(): Promise<void>;
}
