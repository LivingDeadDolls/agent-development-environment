import type { Active } from '../../domain/layout.ts';
import type { Row } from '../../domain/sections.ts';
import type { Task } from '../../domain/workspace.ts';

/** タスクの行から頼めること。Sidebar が作り、どの行も同じものを使う。 */
export interface RowActs {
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
  /** 中のエージェントのタブを出す */
  show: (agent: Active) => void;
  /** 分けたタスクを、たたむか広げる */
  fold: (row: Row) => void;
  /** プラグインの札のページと、待ち受けているポートを、ブラウザーで開く */
  openPage: (task: Task, url: string) => void;
  openPort: (task: Task, port: number) => void;
  archive: (event: MouseEvent, task: Task) => void;
  restore: (event: MouseEvent, task: Task) => void;
  /** 名前を変えている途中のタスク */
  renaming: () => number | null;
  rename: (task: Task) => void;
  /** null なら、変えずに終える */
  renamed: (task: Task, title: string | null) => void;
}
