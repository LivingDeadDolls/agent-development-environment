import type { Message } from '../domain/translate.ts';
import type { Board } from '../domain/workspace.ts';
import type { WorkspacePort } from '../ports/workspace.ts';
import { toMessage } from './to-message.ts';

/** 一覧と、開いているタスク。 */
export class Workspace {
  board = $state.raw<Board>({ projects: [], tasks: [] });
  /** 開いているタスク */
  task = $state<number | null>(null);
  /** 最後の操作の失敗 */
  error = $state.raw<Message | null>(null);
  /** 操作の途中（同じ操作を重ねて始めないため） */
  busy = $state(false);
  readonly #port: WorkspacePort;

  constructor(port: WorkspacePort) {
    this.#port = port;
  }

  load(): Promise<boolean> {
    return this.#run(async () => {
      this.board = await this.#port.board();
    });
  }

  addProject(): Promise<boolean> {
    return this.#run(async () => {
      await this.#port.addProject();
      this.board = await this.#port.board();
    });
  }

  /** タスクを足して開く。 */
  addTask(project: number, title: string): Promise<boolean> {
    return this.#run(async () => {
      const task = await this.#port.addTask(project, title);
      this.board = await this.#port.board();
      this.task = task;
    });
  }

  /** 成功したら true。失敗は error に残す。 */
  async #run(action: () => Promise<void>): Promise<boolean> {
    if (this.busy) return false;
    this.busy = true;
    this.error = null;
    try {
      await action();
      return true;
    } catch (e) {
      this.error = toMessage(e);
      return false;
    } finally {
      this.busy = false;
    }
  }
}
