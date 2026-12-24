import type { Point } from '../domain/patch.ts';
import type { Review, ReviewAct } from '../domain/review.ts';

/** タスクのレビューの記録。失敗したら Message で reject する。 */
export interface ReviewPort {
  read(task: number): Promise<Review>;
  act(task: number, act: ReviewAct): Promise<void>;
  /** メモの番号 → 今の行。from と to は、比べている前と後（ChangesPort の files() の返したもの）。見つからないものは、入っていない */
  places(task: number, from: Point, to: Point): Promise<Record<number, [number, number]>>;
  /** プロジェクトの、起点のブランチの既定を変える。null なら、リモートの既定のブランチ */
  usualBase(project: number, name: string | null): Promise<void>;
  /** まだ渡していないメモを、まとめて渡す。to は、動いているエージェントのタブか、新しく始めるエージェントのプラグイン */
  send(task: number, to: { tab: string } | { agent: string }): Promise<void>;
}
