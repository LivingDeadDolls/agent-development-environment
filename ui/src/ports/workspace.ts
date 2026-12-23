import type { Board, Project, Task } from '../domain/workspace.ts';

/** プロジェクトとタスクの一覧。失敗したら Message で reject する。 */
export interface WorkspacePort {
  board(): Promise<Board>;
  /** フォルダを選んでもらい、一覧に足す。選ばずに閉じたら null */
  addProject(): Promise<Project | null>;
  /** 並べ替え、変えた後の一覧を返す。index は、自分を除いた並びでの場所 */
  moveProject(project: number, index: number): Promise<Board>;
  /** 一覧に出す画像の URL。無ければ null */
  projectImage(project: number): Promise<string | null>;
  addTask(project: number, title: string): Promise<Task>;
  /** 付けた名前を返す（前後の空白は除かれる） */
  renameTask(task: number, title: string): Promise<string>;
  /** 次に起動したときに開くタスクとして覚える */
  openTask(task: number): Promise<void>;
  /** ターミナルも止める。フォルダには触らない */
  removeTask(task: number): Promise<void>;
  /** 中のタスクも消し、ターミナルも止める。フォルダには触らない */
  removeProject(project: number): Promise<void>;
}
