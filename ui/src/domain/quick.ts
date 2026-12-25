import type { Message } from './translate.ts';

/** 新しいタブで実行せずに、使っているタブに入力するだけにする（crates/config/src/quick.rs の Quick::INSERT） */
export const INSERT = 'insert';

/** よく使うコマンド 1 つ。形は crates/app-core/src/commands/quick.rs の quick.list */
export interface Quick {
  name: string;
  /** 打ち込む文字か、エージェントへの指示 */
  run: string;
  /** 空なら、新しいタブで実行する。INSERT か、指示を渡すプラグインのコマンド（`<プラグイン>.<コマンド>`） */
  to: string;
  /** 書いてある所。設定の、プロジェクトだけのものか全体のもの。または、リポジトリのファイル */
  place: 'project' | 'everywhere' | 'repository';
  /** 動かしてよい。リポジトリのものは、利用者が中身を見て、よいとするまで false */
  allowed: boolean;
  /** リポジトリのファイルを読めない理由。このとき、name はファイルの名前 */
  problem: Message | null;
}

/** 書いた中身。 */
export type QuickText = Pick<Quick, 'name' | 'run' | 'to'>;
