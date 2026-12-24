export interface Project {
  id: number;
  name: string;
  path: string;
}

export interface Task {
  id: number;
  project: number;
  title: string;
  /** このタスクだけの作業フォルダ（worktree）。無ければ、プロジェクトのフォルダで作業する */
  folder: string | null;
}

/** 足したタスク。 */
export interface Added {
  task: Task;
  /** 最新のものを取れなかったので、worktree は、前に取ったものから始まっている */
  stale: boolean;
}

/** 一覧の全部。プロジェクトは並べ替えた順、タスクは足した順。 */
export interface Board {
  projects: Project[];
  tasks: Task[];
  /** 最後に開いたタスク。起動したときにだけ見る */
  opened: number | null;
}
