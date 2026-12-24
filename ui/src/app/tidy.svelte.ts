import type { Message } from '../domain/translate.ts';
import type { Board, Task, TaskChange } from '../domain/workspace.ts';
import type { WorkspacePort } from '../ports/workspace.ts';
import { toMessage } from './to-message.ts';

/** 元に戻せる操作の種類 */
export type Act = 'archive' | 'restore' | 'snooze' | 'pin' | 'unpin' | 'state' | 'parent' | 'move';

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
  error: Message | null;
}

type Port = Pick<WorkspacePort, 'changeTasks' | 'moveTasks'>;

/** もう、その値か。片付けたかどうかは、時刻の違いでは見ない */
const is = (task: Task, { archived, ...change }: TaskChange) =>
  (archived === undefined || (archived === null) === (task.archived === null)) && Object.entries(change).every(([key, value]) => task[key as keyof TaskChange] === value);
const nowSeconds = () => Math.floor(Date.now() / 1000);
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
  archive = (tasks: number[], next: number | null) => this.#change('archive', tasks, { archived: nowSeconds() }, next);
  /** until（UNIX 秒）まで、一覧から除く。0 なら、確認待ちになるまで。next は archive と同じ。 */
  snooze = (tasks: number[], until: number, next: number | null) => this.#change('snooze', tasks, { snoozed: until }, next);
  /** 片付けたか、スヌーズしたものを、一覧に戻す。 */
  restore = (tasks: number[]) => this.#change('restore', tasks, { archived: null, snoozed: null });
  state = (tasks: number[], state: string) => this.#change('state', tasks, { state });
  /** 親の下に入れる。null なら、出す。 */
  nest = (tasks: number[], parent: number | null) => this.#change('parent', tasks, { parent });

  /** 並んでいる順のまま、before の前（null なら、最後）に動かす。 */
  move(tasks: number[], before: number | null): Promise<void> {
    return this.#queue(async () => {
      const all = this.#list.board.tasks;
      const back = this.#moveBack(tasks);
      const board = await this.#port.moveTasks(tasks, before);
      if (board.tasks.every(({ id }, i) => id === all[i]?.id)) return;
      this.#done(board, { act: 'move', tasks: all.filter(({ id }) => tasks.includes(id)), back, left: null });
    });
  }

  /** 一覧の before の前に動かす。to は、そこにあるものにする変更（ピン留め・状態・親）。move でなければ、並びは変えない。 */
  place(tasks: Task[], to: Pick<TaskChange, 'pinned' | 'state' | 'parent'>, before: number | null, move = true): Promise<void> {
    const ids = idsOf(tasks);
    const all = this.#list.board.tasks;
    // 一緒に動かすものの前には、入れられない。その次のものの前にする
    const at = all.findIndex(({ id }) => id === before);
    const next = at < 0 ? null : (all.slice(at).find(({ id }) => !ids.includes(id))?.id ?? null);
    const change = { ...to, archived: null, snoozed: null };
    const others = tasks.filter((task) => !is(task, change));
    if (!others.length) return move ? this.move(ids, next) : Promise.resolve();
    return this.#queue(async () => {
      const back = others.some((task) => task.archived !== null || task.snoozed !== null);
      const differs = (key: 'pinned' | 'state') => to[key] !== undefined && others.some((task) => task[key] !== to[key]);
      const act = back ? 'restore' : differs('pinned') ? (to.pinned ? 'pin' : 'unpin') : differs('state') ? 'state' : 'parent';
      const steps = [...(move ? this.#moveBack(ids) : []), ...this.#changeBack(others, change)];
      const changed = await this.#port.changeTasks(ids, change);
      this.#done(move ? await this.#port.moveTasks(ids, next) : changed, { act, tasks, back: steps, left: null });
    });
  }

  /** 今の並びに戻す手順。後ろのものから、元の隣の前に戻す。 */
  #moveBack(ids: number[]): Done['back'] {
    const all = this.#list.board.tasks;
    const moved = all.filter(({ id }) => ids.includes(id));
    return moved.toReversed().map((task) => () => this.#port.moveTasks([task.id], all[all.indexOf(task) + 1]?.id ?? null));
  }

  /** change で変わる項目を、今の値に戻す手順。同じ値だったものは、まとめて戻す。 */
  #changeBack(tasks: Task[], change: TaskChange): Done['back'] {
    const before = new Map<string, number[]>();
    for (const task of tasks) {
      const values = JSON.stringify(Object.fromEntries(Object.keys(change).map((key) => [key, task[key as keyof TaskChange]])));
      before.set(values, [...(before.get(values) ?? []), task.id]);
    }
    return [...before].map(([values, ids]) => () => this.#port.changeTasks(ids, JSON.parse(values) as TaskChange));
  }

  /** 最後にしたことを、元に戻す。 */
  undo(): Promise<void> {
    const { last } = this;
    this.last = null;
    return this.#queue(async () => {
      for (const step of last?.back ?? []) this.#list.board = await step();
      if (last?.left && this.#list.task === last.left.to) this.#list.task = last.left.from;
    });
  }

  #change(act: Act, ids: number[], change: TaskChange, next: number | null = null): Promise<void> {
    return this.#queue(async () => {
      const tasks = this.#list.board.tasks.filter((task) => ids.includes(task.id) && !is(task, change));
      if (!tasks.length) return;
      const back = this.#changeBack(tasks, change);
      const board = await this.#port.changeTasks(idsOf(tasks), change);
      const open = (act === 'archive' || act === 'snooze') && tasks.find(({ id }) => id === this.#list.task);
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
