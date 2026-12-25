import type { Task } from '../../domain/workspace.ts';

/** まとめて操作するために選んだタスク。⌘ を押しながらのクリックで足し、⇧ を押しながらで、そこまでを選ぶ。 */
export class Chosen {
  /** 選んだ番号。もう出ていないものも残ることがある */
  #ids = $state.raw<ReadonlySet<number>>(new Set());
  /** ⇧ で選ぶときの、もう片方の端 */
  #from: number | null = null;
  /** 出ている行の、上からの順 */
  readonly #shown: () => Task[];

  constructor(shown: () => Task[]) {
    this.#shown = shown;
  }

  readonly tasks = $derived.by(() => this.#shown().filter(({ id }) => this.#ids.has(id)));

  has = (id: number): boolean => this.#ids.has(id);

  toggle(id: number): void {
    this.#ids = this.#ids.has(id) ? new Set([...this.#ids].filter((one) => one !== id)) : new Set([...this.#ids, id]);
    this.#from = id;
  }

  /** 最後に選んだものから、id までにする。まだ選んでいなければ、from（開いているタスク）から。 */
  extend(id: number, from: number | null): void {
    const ids = this.#shown().map((task) => task.id);
    this.#from ??= from ?? id;
    const [a, b] = [ids.indexOf(this.#from), ids.indexOf(id)].toSorted((a, b) => a - b);
    this.#ids = new Set(a < 0 ? [id] : ids.slice(a, b + 1));
  }

  only(ids: number[]): void {
    this.#ids = new Set(ids);
    this.#from = ids[0] ?? null;
  }

  clear(): void {
    if (this.#ids.size) this.#ids = new Set();
    this.#from = null;
  }

  /** そのタスクを操作するときの相手。選んだ中の 1 つなら、選んだ全部。 */
  with = (task: Task): Task[] => (this.has(task.id) ? this.tasks : [task]);
}
