import type { Status } from '../../domain/layout.ts';
import type { Task } from '../../domain/workspace.ts';

/** タスクの行から頼めることと、行に出すもの。Sidebar が作り、どの行も同じものを使う。 */
export interface RowActs {
  statusOf: (tasks: number[]) => Status | null;
  /** 中で動いているものの名前 */
  programsOf: (tasks: number[]) => string[];
  /** 未読か、まだ見ていない結果がある */
  isNew: (task: Task) => boolean;
  /** Tab で止まる行（1 つだけ。ほかの行へは、矢印のキーで移る） */
  isStop: (task: Task) => boolean;
  /** まとめて操作するために選んでいる */
  isChosen: (task: Task) => boolean;
  /** ドラッグの印。spot は、タスクの番号か、段の見出しの番号 */
  marksOf: (spot: number) => Record<'dragged' | 'before' | 'after', boolean>;
  press: (event: PointerEvent, task: Task) => void;
  swallow: (event: MouseEvent) => void;
  /** 開く。⌘ か ⇧ を押しながらなら、選ぶ */
  pick: (event: MouseEvent, task: Task) => void;
  archive: (event: MouseEvent, task: Task) => void;
  restore: (event: MouseEvent, task: Task) => void;
  /** 名前を変えている途中のタスク */
  renaming: () => number | null;
  rename: (task: Task) => void;
  /** null なら、変えずに終える */
  renamed: (task: Task, title: string | null) => void;
}
