import type { Quick, QuickText } from '../domain/quick.ts';

/** よく使うコマンド。失敗したら Message で reject する。 */
export interface QuickPort {
  /** タスクで使えるもの。プロジェクトだけのもの、全体のもの、リポジトリのものの順 */
  list(task: number): Promise<Quick[]>;
  /** 動かす。新しいタブで動かすものは、そのタブを前に出す */
  run(task: number, name: string): Promise<void>;
  /** リポジトリのものを、動かしてよいとする。見せた中身を渡す */
  allow(task: number, quick: QuickText): Promise<void>;
  /** 登録するか、書き換える。project が null なら、全体のもの。was は、名前を変えるときの、前の名前 */
  set(quick: QuickText, project: number | null, was: string | null): Promise<void>;
  remove(name: string, project: number | null): Promise<void>;
}
