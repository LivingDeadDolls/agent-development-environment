import type { Board, Project, Task } from '../domain/workspace.ts';

/** プロジェクトとタスクの一覧。失敗したら Message で reject する。 */
export interface WorkspacePort {
  board(): Promise<Board>;
  /** フォルダを選んでもらい、一覧に足す。選ばずに閉じたら null */
  addProject(): Promise<Project | null>;
  addTask(project: number, title: string): Promise<Task>;
}
