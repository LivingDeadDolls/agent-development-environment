import type { Message } from '../domain/translate.ts';
import type { Board, Task, TaskChange } from '../domain/workspace.ts';
import type { WorkspacePort } from '../ports/workspace.ts';
import { toMessage } from './to-message.ts';

/** 元に戻せる操作の種類 */
export type Act = 'archive' | 'restore' | 'pin' | 'unpin' | 'move';

interface Done {
  act: Act;
  tasks: Task[];
  /** 元に戻す手順。順に行う */
  back: (() => Promise<Board>)[];
  /** 一覧から除いたので閉じた、開いていたタスクと、代わりに開いたもの */
  left: { from: number; to: number | null } | null;
}

/** 一覧と、選んでいるもの（Workspace のうち、ここで使う分） */
interface List {
  board: Board;
  task: number | null;
  project: number | null;
  readonly home: boolean;
  error: Message | null;
}

type Port = Pick<WorkspacePort, 'changeTasks' | 'moveTasks'>;

/** もう、その値か。片付けたかどうかは、時刻の違いでは見ない */
const is = (task: Task, { pinned, archived }: TaskChange) => (pinned === undefined || pinned === task.pinned) && (archived === undefined || (archived === null) === (task.archived === null));
const idsOf = (tasks: Task[]) => tasks.map(({ id }) => id);

/** タスクの整理。どれも、すぐ後なら元に戻せる。失敗は、ほかの失敗と同じ所に出す。 */
export class Tidy {
  /** 最後にしたこと。知らせ（UndoBar）を出している間だけある */
  last = $state.raw<Done | null>(null);
  readonly #port: Port;
  readonly #list: List;
  /** 頼んだ順に行うための列 */
  #turn: Promise<unknown> = Promise.resolve();

  constructor(port: Port, list: List) {
    this.#port = port;
    this.#list = list;
  }

  pin = (tasks: number[], on: boolean) => this.#change(on ? 'pin' : 'unpin', tasks, { pinned: on });

  /** 片付ける。開いているタスクなら、代わりに next（無ければ、そのプロジェクト）を開く。 */
  archive = (tasks: number[], next: number | null) => this.#change('archive', tasks, { archived: Math.floor(Date.now() / 1000) }, next);
  restore = (tasks: number[]) => this.#change('restore', tasks, { archived: null });

  /** 並んでいる順のまま、before の前（null なら、最後）に動かす。 */
  move(tasks: number[], before: number | null): Promise<void> {
    return this.#queue(async () => {
      const all = this.#list.board.tasks;
      const moved = all.filter(({ id }) => tasks.includes(id));
      const board = await this.#port.moveTasks(tasks, before);
      if (board.tasks.every(({ id }, i) => id === all[i]?.id)) return;
      // 後ろのものから、元の隣の前に戻す
      const back = moved.toReversed().map((task) => () => this.#port.moveTasks([task.id], all[all.indexOf(task) + 1]?.id ?? null));
      this.#done(board, { act: 'move', tasks: moved, back, left: null });
    });
  }

  /** ほかの段から、一覧の（pinned なら、ピン留めの段の）before の前に動かす。 */
  place(task: Task, pinned: boolean, before: number | null): Promise<void> {
    const change = { pinned, archived: null };
    if (is(task, change)) return this.move([task.id], before);
    return this.#queue(async () => {
      const all = this.#list.board.tasks;
      const next = all[all.findIndex(({ id }) => id === task.id) + 1]?.id ?? null;
      await this.#port.changeTasks([task.id], change);
      const board = await this.#port.moveTasks([task.id], before);
      const back = [() => this.#port.changeTasks([task.id], { pinned: task.pinned, archived: task.archived }), () => this.#port.moveTasks([task.id], next)];
      this.#done(board, { act: task.archived !== null ? 'restore' : pinned ? 'pin' : 'unpin', tasks: [task], back, left: null });
    });
  }

  /** 最後にしたことを、元に戻す。 */
  undo(): Promise<void> {
    const { last } = this;
    this.last = null;
    return this.#queue(async () => {
      for (const step of last?.back ?? []) this.#list.board = await step();
      if (!last?.left) return;
      const { from, to } = last.left;
      // 次が無くて開いた、プロジェクトのフォルダを見ている間も、戻す
      if (this.#list.task === to || (to === null && this.#list.home)) this.#list.task = from;
    });
  }

  #change(act: Act, ids: number[], change: TaskChange, next: number | null = null): Promise<void> {
    return this.#queue(async () => {
      const tasks = this.#list.board.tasks.filter((task) => ids.includes(task.id) && !is(task, change));
      if (!tasks.length) return;
      const board = await this.#port.changeTasks(idsOf(tasks), change);
      // 前の値が同じものは、まとめて戻す
      const before = new Map<string, number[]>();
      for (const task of tasks) {
        const values = JSON.stringify(Object.fromEntries(Object.keys(change).map((key) => [key, task[key as keyof TaskChange]])));
        before.set(values, [...(before.get(values) ?? []), task.id]);
      }
      const back = [...before].map(([values, ids]) => () => this.#port.changeTasks(ids, JSON.parse(values) as TaskChange));
      const open = act === 'archive' && tasks.find(({ id }) => id === this.#list.task);
      this.#done(board, { act, tasks, back, left: open ? { from: open.id, to: next } : null });
      if (!open) return;
      if (next === null) this.#list.project = open.project;
      else this.#list.task = next;
    });
  }

  /** 続けてした同じ種類のものは、まとめて元に戻す。 */
  #done(board: Board, { act, tasks, back, left }: Done): void {
    this.#list.board = board;
    const before = this.last?.act === act ? this.last : null;
    this.last = {
      act,
      tasks: [...(before?.tasks ?? []).filter(({ id }) => !idsOf(tasks).includes(id)), ...tasks],
      back: [...back, ...(before?.back ?? [])],
      left: left && before?.left ? { from: before.left.from, to: left.to } : (left ?? before?.left ?? null),
    };
  }

  #queue(act: () => Promise<void>): Promise<void> {
    const done = this.#turn.then(act).catch((e) => void (this.#list.error = toMessage(e)));
    this.#turn = done;
    return done;
  }
}
