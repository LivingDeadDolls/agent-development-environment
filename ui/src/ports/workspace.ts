import type { Board, Branch, Launch, Place, Plan, Port, Task, TaskChange, View, Worktree } from '../domain/workspace.ts';

/** プロジェクトとタスクの一覧。失敗したら Message で reject する。 */
export interface WorkspacePort {
  board(): Promise<Board>;
  /** 並べ替え、変えた後の一覧を返す。index は、自分を除いた並びでの場所 */
  moveProject(project: number, index: number): Promise<Board>;
  /** 表示名を変え、変えた後の一覧を返す。空なら、フォルダの名前に戻す */
  renameProject(project: number, name: string): Promise<Board>;
  /** フォルダを選び直してもらい、変えた後の一覧を返す。選ばずに閉じたら null */
  relocateProject(project: number): Promise<Board | null>;
  /** 一覧に出す画像を選んでもらい、変えた後の一覧を返す。選ばずに閉じたら null */
  chooseProjectIcon(project: number): Promise<Board | null>;
  /** 一覧に出す画像を、自動で探すものに戻し、変えた後の一覧を返す */
  resetProjectIcon(project: number): Promise<Board>;
  /** 一覧に出す画像の URL。無ければ null */
  projectImage(project: number): Promise<string | null>;
  /** タスクだけの作業フォルダ（worktree）を作れるプロジェクトか */
  canHaveWorktrees(project: number): Promise<boolean>;
  /** worktree の起点に選べるブランチ。最近のものから */
  branches(project: number): Promise<Branch[]>;
  /** 一覧に足し、残っていること（worktree を作るなど）を裏で始める。題が空なら、最初の指示の 1 行目から付け、中の会話の題に合わせる */
  addTask(project: number, title: string, plan: Plan): Promise<Task>;
  /** プロジェクトを選ばずに、空のフォルダで始めるタスクを足す */
  addScratchTask(title: string, launch: Launch | null): Promise<Task>;
  /** プロジェクトを選ばずに始めたタスクのフォルダを、プロジェクトにし、変えた後の一覧を返す */
  promoteTask(task: number): Promise<Board>;
  /** プロジェクトのフォルダで作業しているタスクを、worktree に移す。できるまで待つ */
  moveOut(task: number, place: Place): Promise<void>;
  /** moveOut を、途中でやめさせる */
  stopMoving(task: number): Promise<void>;
  /** 止まったタスクの続きを始める。skip なら、止まった所を飛ばす（worktree なら、プロジェクトのフォルダで作業する） */
  resumeTask(task: number, skip: boolean): Promise<void>;
  /** 名前を変え、変えた後の一覧を返す。空なら、中の会話の題に合わせる */
  renameTask(task: number, title: string): Promise<Board>;
  /** ピン留めなどを変え、変えた後の一覧を返す。もう無いタスクは飛ばす */
  changeTasks(tasks: number[], change: TaskChange): Promise<Board>;
  /** 並んでいる順のまま、before の前（null なら、最後）に動かし、変えた後の一覧を返す */
  moveTasks(tasks: number[], before: number | null): Promise<Board>;
  /** 中のターミナルを全部止める。タブは残り、開くと新しいシェルで始まる */
  stopTasks(tasks: number[]): Promise<void>;
  /** 空なら、グループから外す。変えた後の一覧を返す */
  groupProject(project: number, group: string): Promise<Board>;
  /** それぞれのタスクの作業フォルダで、今選んでいるブランチ */
  taskBranches(): Promise<[task: number, branch: string][]>;
  /** 中で動いているものが待ち受けているポート。調べるのに 0.3 秒ほどかかる */
  ports(): Promise<Port[]>;
  /** そのポートを開いているプロセスを終わらせる */
  stopPort(pid: number, port: number): Promise<void>;
  /** 覚えてある、サイドバーの見せ方。無い項目もある（前の版が保存したもの）。まだ覚えていなければ null */
  view(): Promise<Partial<View> | null>;
  saveView(view: View): Promise<void>;
  /** 次に起動したときに開くタスクとして覚え、未読の印を消す */
  openTask(task: number): Promise<void>;
  /** ターミナルも止め、worktree も消す。keep なら、worktree は残す。save なら、失うものを、後で取り出せる所（git の stash など）に移してから消す */
  removeTask(task: number, keep: boolean, save: boolean): Promise<void>;
  /** タスクの worktree は、このアプリが作ったものか。worktree が無ければ null */
  madeWorktree(task: number): Promise<boolean | null>;
  /** 今ある worktree の全部。多いと時間がかかる */
  worktrees(): Promise<Worktree[]>;
  /** フォルダの大きさ（バイト）。時間がかかる。分からなければ null */
  folderSize(folder: string): Promise<number | null>;
  /** どのタスクのものでもない worktree を消す。save は、removeTask と同じ */
  removeWorktree(project: number, folder: string, save: boolean): Promise<void>;
  /** 中のタスクも消し、ターミナルも止める。フォルダには触らない */
  removeProject(project: number): Promise<void>;
}
