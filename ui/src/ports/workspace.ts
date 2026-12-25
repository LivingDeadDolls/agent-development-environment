import type { Added, Board, Project } from '../domain/workspace.ts';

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
  /** worktree は、作る worktree のブランチの名前。空なら自動で付ける。null なら作らない */
  addTask(project: number, title: string, worktree: string | null): Promise<Added>;
  /** 付けた名前を返す（前後の空白は除かれる） */
  renameTask(task: number, title: string): Promise<string>;
  /** 次に起動したときに開くタスクとして覚える */
  openTask(task: number): Promise<void>;
  /** ターミナルも止め、worktree も消す。keep なら、worktree は残す。skipCleanup なら、消す前のコマンドを動かさない */
  removeTask(task: number, keep: boolean, skipCleanup: boolean): Promise<void>;
  /** 中のタスクも消し、ターミナルも止める。フォルダには触らない */
  removeProject(project: number): Promise<void>;
}
