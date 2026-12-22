import type { Message } from '../domain/translate.ts';
import type { Board } from '../domain/workspace.ts';
import type { WorkspacePort } from '../ports/workspace.ts';
import { toMessage } from './to-message.ts';

/** 一覧と、開いているタスク。 */
export class Workspace {
  board = $state.raw<Board>({ projects: [], tasks: [] });
  /** 開いているタスク */
  task = $state<number | null>(null);
  /** 一覧の読み込みか、プロジェクトの追加の失敗 */
  error = $state.raw<Message | null>(null);
  /** プロジェクトを追加している（フォルダの選択を 2 つ開かないため） */
  adding = $state(false);
  readonly #port: WorkspacePort;

  constructor(port: WorkspacePort) {
    this.#port = port;
  }

  async load(): Promise<void> {
    try {
      this.board = await this.#port.board();
    } catch (e) {
      this.error = toMessage(e);
    }
  }

  async addProject(): Promise<void> {
    this.adding = true;
    this.error = null;
    try {
      const project = await this.#port.addProject();
      // もうあるフォルダを選んだときは、その項目が返る
      if (!project || this.board.projects.some((p) => p.id === project.id)) return;
      this.board = { ...this.board, projects: [...this.board.projects, project] };
    } catch (e) {
      this.error = toMessage(e);
    } finally {
      this.adding = false;
    }
  }

  /** タスクを一覧に足し、番号を返す。失敗したら Message で reject する。 */
  async addTask(project: number, title: string): Promise<number> {
    const task = await this.#port.addTask(project, title);
    this.board = { ...this.board, tasks: [...this.board.tasks, task] };
    return task.id;
  }
}
