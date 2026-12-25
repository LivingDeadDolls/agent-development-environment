import type { Config, ConfigChange, LoadedConfig, WorktreeConfig } from '../domain/config.ts';

/** 設定の保存先。 */
export interface ConfigPort {
  load(): Promise<LoadedConfig>;
  /** 渡した項目だけを変える。使える値に直した、設定の全部を返す。失敗したら Message で reject する */
  change(change: ConfigChange): Promise<Config>;
  /** プロジェクトの、worktree を作ったときと消す前のコマンドを 1 つ変える。失敗したら Message で reject する */
  setWorktree(project: number, item: keyof WorktreeConfig, value: string): Promise<void>;
  /** 窓の背景にする画像を選んでもらい、設定に書く。変えた後の設定と、画像の URL を返す。選ばずに閉じたら null。使えない画像なら Message で reject する */
  chooseBackground(): Promise<[config: Config, url: string] | null>;
  /** 窓の背景にする画像の URL。選んでいなければ null。読めなければ Message で reject する */
  background(): Promise<string | null>;
  /** 設定ファイルを、文字を編集するアプリで開く。失敗したら Message で reject する */
  open(): Promise<void>;
}
