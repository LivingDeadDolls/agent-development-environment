import type { Board, Branch, Cleanup, Plan, Project, Task, TaskChange, View } from '../domain/workspace.ts';

/** プロジェクトとタスクの一覧。失敗したら Message で reject する。 */
export interface WorkspacePort {
  board(): Promise<Board>;
  /** フォルダを選んでもらい、一覧に足す。選ばずに閉じたら null */
  addProject(): Promise<Project | null>;
  /** 並べ替え、変えた後の一覧を返す。index は、自分を除いた並びでの場所 */
  moveProject(project: number, index: number): Promise<Board>;
  /** 表示名を変え、変えた後の一覧を返す。空なら、フォルダの名前に戻す */
  renameProject(project: number, name: string): Promise<Board>;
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
  /** 起点を決めていないときに使うブランチの名前。どのブランチにもいなければ null */
  defaultBase(project: number): Promise<string | null>;
  /** プロジェクトのフォルダそのものを開くためのタスク（Task.home）。まだ無ければ作られる */
  homeTask(project: number): Promise<Task>;
  /** リモートのブランチの、最新のものを取る。取れたら true */
  fetchBranches(project: number): Promise<boolean>;
  /** これから、base から worktree を作りそうなので、先に用意しておく */
  prepareWorktree(project: number, base: string): Promise<void>;
  /** 一覧に足し、残っていること（worktree を作るなど）を裏で始める。題が空なら、最初の指示の 1 行目から付ける */
  addTask(project: number, title: string, plan: Plan): Promise<Task>;
  /** 止まったタスクの続きを始める。skip なら、止まった所を飛ばす（worktree なら、プロジェクトのフォルダで作業する） */
  resumeTask(task: number, skip: boolean): Promise<void>;
  /** 付けた名前を返す（前後の空白は除かれる） */
  renameTask(task: number, title: string): Promise<string>;
  /** ピン留めなどを変え、変えた後の一覧を返す。もう無いタスクは飛ばす */
  changeTasks(tasks: number[], change: TaskChange): Promise<Board>;
  /** 並んでいる順のまま、before の前（null なら、最後）に動かし、変えた後の一覧を返す */
  moveTasks(tasks: number[], before: number | null): Promise<Board>;
  /** 覚えてある、サイドバーの見せ方。無い項目もある（前の版が保存したもの）。まだ覚えていなければ null */
  view(): Promise<Partial<View> | null>;
  saveView(view: View): Promise<void>;
  /** 次に起動したときに開くタスクとして覚える */
  openTask(task: number): Promise<void>;
  /** ターミナルも止め、worktree も消す。keep なら、worktree は残す */
  removeTask(task: number, keep: boolean, cleanup: Cleanup): Promise<void>;
  /** 中のタスクも消し、ターミナルも止める。フォルダには触らない */
  removeProject(project: number): Promise<void>;
}
