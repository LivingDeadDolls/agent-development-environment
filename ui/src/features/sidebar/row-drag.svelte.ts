import { Reorder } from '../../components/reorder.svelte.ts';
import { landing, spotOf, type Landing, type Section } from '../../domain/sections.ts';
import type { Task } from '../../domain/workspace.ts';

interface Shown {
  list: () => HTMLElement;
  sections: () => Section[];
  /** 手で並べているか。そうでなければ、ほかの段へ移せるだけ */
  manual: () => boolean;
  /** 全部のタスク */
  all: () => Task[];
  /** 一緒に動かすもの（つかんだものも入る） */
  group: (task: Task) => Task[];
  /** tasks は、その段に入れられるものだけ */
  drop: (tasks: Task[], to: Landing) => void;
}

/** タスクの行のドラッグ。段の間でも動かせる。行と見出しには、番号（data-spot）を付けておく。 */
export class RowDrag {
  readonly #shown: Shown;
  readonly #rows: Reorder;

  /** 部品を作るときに呼ぶ */
  constructor(shown: Shown) {
    this.#shown = shown;
    const drawn = () => [...shown.list().querySelectorAll<HTMLElement>('[data-spot]')];
    this.#rows = new Reorder(
      'y',
      () => drawn().map(({ dataset }) => Number(dataset.spot)),
      drawn,
      (id, index) => {
        const to = this.#landingAt(id, index);
        // プロジェクトの段には、そのプロジェクトのものだけが入る
        if (to) shown.drop(to.section === `${to.task.project}` ? shown.group(to.task).filter(({ project }) => project === to.task.project) : shown.group(to.task), to);
      },
    );
  }

  /** 見えている段の見出しとタスクを、上から並べたもの */
  readonly #spots = $derived.by(() => this.#shown.sections().flatMap(({ open, rows }, i) => [spotOf(i), ...(open ? rows.map(({ task }) => task.id) : [])]));

  #landingAt(id: number, index: number) {
    const task = this.#shown.all().find((one) => one.id === id);
    const others = this.#spots.filter((spot) => spot !== id);
    const to = task && landing(task, others, index, this.#shown.all(), this.#shown.sections(), this.#shown.manual());
    return to ? { ...to, task, others } : null;
  }

  readonly #marked = $derived.by((): Partial<Record<'dragged' | 'before' | 'after', number>> => {
    const { dragging } = this.#rows;
    const to = dragging && dragging.index !== null && this.#landingAt(dragging.id, dragging.index);
    if (!to) return { dragged: dragging?.id };
    const at = Math.max(dragging.index!, 1);
    // 段の終わりに入るときは、次の段の見出しの上ではなく、最後のものの下に出す
    return { dragged: dragging.id, ...(to.others[at] > 0 ? { before: to.others[at] } : { after: to.others[at - 1] }) };
  });

  /** 入る場所の印（reorder.svelte.ts の marks と同じ形）。 */
  marks = (spot: number) => ({ dragged: this.#marked.dragged === spot, before: this.#marked.before === spot, after: this.#marked.after === spot });
  press = (event: PointerEvent, task: number) => this.#rows.press(event, task);
  /** ドラッグの後の、押したことにもなるのを捨てる */
  swallow = (event: MouseEvent) => this.#rows.swallow(event);
}
