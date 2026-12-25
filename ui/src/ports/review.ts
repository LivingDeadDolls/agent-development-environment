import type { Point } from '../domain/patch.ts';
import type { Recipient, Review, ReviewAct } from '../domain/review.ts';

/** タスクのレビューの記録。失敗したら Message で reject する。 */
export interface ReviewPort {
  read(task: number): Promise<Review>;
  act(task: number, act: ReviewAct): Promise<void>;
  /** メモの番号 → 今の行。from と to は、比べている前と後（ChangesPort の files() の返したもの）。見つからないものは、入っていない */
  places(task: number, from: Point, to: Point): Promise<Record<number, [number, number]>>;
  
  /** まだ渡していないメモを、まとめて渡す */
  send(task: number, to: Recipient): Promise<void>;
  /** 指示を渡す */
  ask(task: number, to: Recipient, text: string): Promise<void>;
}
