/** これだけ動いたら、押したのではなくドラッグ */
const DRAG = 4;

/** 並びの外へ持っていったときの扱い。 */
interface Outside {
  /** ここで放せば外に落ちるなら true。並びの中（並べ替え）なら false */
  over(event: PointerEvent, id: number): boolean;
  drop(id: number): void;
  /** ドラッグが終わった */
  leave(): void;
}

/** ドラッグしているものと、放したときの場所（自分を除いた並びでの番号。並びの外なら null） */
export type Dragging = { id: number; index: number | null } | null;

/** 入る場所の印。ids は、並びの全部。 */
export function marks(dragging: Dragging, ids: number[], id: number) {
  const others = ids.filter((other) => other !== dragging?.id);
  return {
    dragged: dragging?.id === id,
    before: !!dragging && dragging.index !== null && others[dragging.index] === id,
    after: !!dragging && dragging.index !== null && dragging.index >= others.length && others.at(-1) === id,
  };
}

/** `at` で放したときに入る番号。others は、自分を除いた並び。 */
export function slotAt(axis: 'x' | 'y', others: Element[], at: number): number {
  const middles = others.map((el) => el.getBoundingClientRect()).map((r) => (axis === 'x' ? r.left + r.width / 2 : r.top + r.height / 2));
  return middles.filter((middle) => middle < at).length;
}

/**
 * 並んだもののドラッグでの並べ替え。つかむ要素の onpointerdown に press、onclickcapture に swallow を付ける。
 * 入る場所の印は、項目の要素に `class={classes(id)}` で付ける。
 */
export class Reorder {
  dragging = $state.raw<Dragging>(null);
  readonly #axis: 'x' | 'y';
  readonly #ids: () => number[];
  readonly #elements: () => Iterable<Element>;
  readonly #drop: (id: number, index: number) => void;
  readonly #outside: Outside | undefined;
  #pressed: { id: number; x: number; y: number; on: HTMLElement } | null = null;
  #dropped = false;

  /** 部品を作るときに呼ぶ。elements は、ids と同じ順の要素 */
  constructor(axis: 'x' | 'y', ids: () => number[], elements: () => Iterable<Element>, drop: (id: number, index: number) => void, outside?: Outside) {
    this.#axis = axis;
    this.#ids = ids;
    this.#elements = elements;
    this.#drop = drop;
    this.#outside = outside;
    // どこの上でもカーソルを変えるため、画面全体に印を付ける（app.css）。途中で画面から消えても、印は外れる
    // 入る場所が変わるたびに印を付け直すと、画面全体のスタイルが計算し直される
    const active = $derived(this.dragging !== null);
    $effect(() => {
      if (!active) return;
      document.documentElement.classList.add('dragging');
      return () => document.documentElement.classList.remove('dragging');
    });
    $effect(() => this.cancel);
  }

  classes(id: number) {
    return marks(this.dragging, this.#ids(), id);
  }

  press(event: PointerEvent, id: number) {
    if (event.button !== 0 || event.ctrlKey) return;
    this.#pressed = { id, x: event.clientX, y: event.clientY, on: event.currentTarget as HTMLElement };
    // 窓で受ける。つかんだ要素で受けると、素早く動かしたときに、最初の動きがもう要素の外で、始まらない
    addEventListener('pointermove', this.move);
    addEventListener('pointerup', this.release);
    addEventListener('pointercancel', this.cancel);
    addEventListener('keydown', this.escape, true);
  }

  /** ドラッグ中の Esc は、やめる。先に受けて、下には渡さない（ターミナルに届くと、中のエージェントが中断と受け取る） */
  escape = (event: KeyboardEvent) => {
    if (event.key !== 'Escape' || !this.dragging) return;
    event.preventDefault();
    event.stopPropagation();
    this.cancel();
  };

  move = (event: PointerEvent) => {
    // 外で放すと、放したことが届かない
    if (!(event.buttons & 1)) return this.cancel();
    if (!this.#pressed) return;
    const { id, x, y, on } = this.#pressed;
    const [dx, dy] = [event.clientX - x, event.clientY - y];
    const far = this.#outside ? Math.hypot(dx, dy) : Math.abs(this.#axis === 'x' ? dx : dy);
    if (!this.dragging && far < DRAG) return;
    on.setPointerCapture(event.pointerId);
    if (this.#outside?.over(event, id)) {
      this.dragging = { id, index: null };
      return;
    }
    const at = this.#axis === 'x' ? event.clientX : event.clientY;
    const ids = this.#ids();
    const others = [...this.#elements()].filter((_, i) => ids[i] !== id);
    this.dragging = { id, index: slotAt(this.#axis, others, at) };
  };

  release = () => {
    if (this.dragging) {
      const { id, index } = this.dragging;
      if (index === null) this.#outside?.drop(id);
      else this.#drop(id, index);
      this.#dropped = true;
      setTimeout(() => (this.#dropped = false));
    }
    this.cancel();
  };

  cancel = () => {
    this.#pressed = null;
    this.dragging = null;
    this.#outside?.leave();
    removeEventListener('pointermove', this.move);
    removeEventListener('pointerup', this.release);
    removeEventListener('pointercancel', this.cancel);
    removeEventListener('keydown', this.escape, true);
  };

  /** 元の場所の近くで放すと、押したことにもなる */
  swallow = (event: MouseEvent) => {
    if (this.#dropped) event.stopPropagation();
  };
}
