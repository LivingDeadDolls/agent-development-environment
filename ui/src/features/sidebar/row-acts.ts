import type { Status } from '../../domain/layout.ts';
import type { Task } from '../../domain/workspace.ts';

/** タスクの行から頼めることと、行に出すもの。Sidebar が作り、どの行も同じものを使う。 */
export interface RowActs {
  statusOf: (tasks: number[]) => Status | null;
  /** 中で動いているものの名前 */
  programsOf: (tasks: number[]) => string[];
  /** Tab で止まる行（1 つだけ。ほかの行へは、矢印のキーで移る） */
  isStop: (task: Task) => boolean;
  /** ドラッグの印（reorder.svelte.ts の marks と同じ形）。spot は、タスクの番号か、段の見出しの番号 */
  marksOf: (spot: number) => Record<'dragged' | 'before' | 'after', boolean>;
  press: (event: PointerEvent, task: Task) => void;
  /** ドラッグの後の、押したことにもなるのを捨てる */
  swallow: (event: MouseEvent) => void;
  pick: (task: Task) => void;
  /** プロジェクトのフォルダを開く */
  pickProject: (project: number) => void;
  archive: (event: MouseEvent, task: Task) => void;
  restore: (event: MouseEvent, task: Task) => void;
  /** 名前を変えている途中のタスク */
  renaming: () => number | null;
  rename: (task: Task) => void;
  /** null なら、変えずに終える */
  renamed: (task: Task, title: string | null) => void;
}
