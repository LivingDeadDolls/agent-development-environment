/** これだけ動いたら、押したのではなくドラッグ */
const DRAG = 4;

/**
 * 並んだもののドラッグでの並べ替え。つかむ要素に press・move・release・cancel と、onclickcapture に swallow を付ける。
 * 入る場所の印は、項目の要素に `class={classes(id)}` で付ける。
 */
export class Reorder {
  /** ドラッグしているものと、放したときの場所（自分を除いた並びでの番号） */
  dragging = $state.raw<{ id: number; index: number } | null>(null);
  readonly #axis: 'x' | 'y';
  readonly #ids: () => number[];
  readonly #elements: () => Iterable<Element>;
  readonly #drop: (id: number, index: number) => void;
  #pressed: { id: number; at: number } | null = null;
  #dropped = false;

  /** 部品を作るときに呼ぶ。elements は、ids と同じ順の要素 */
  constructor(axis: 'x' | 'y', ids: () => number[], elements: () => Iterable<Element>, drop: (id: number, index: number) => void) {
    this.#axis = axis;
    this.#ids = ids;
    this.#elements = elements;
    this.#drop = drop;
    // どこの上でもカーソルを変えるため、画面全体に印を付ける（app.css）。途中で画面から消えても、印は外れる
    $effect(() => {
      if (!this.dragging) return;
      document.documentElement.classList.add('dragging');
      return () => document.documentElement.classList.remove('dragging');
    });
  }

  #at = (event: PointerEvent) => (this.#axis === 'x' ? event.clientX : event.clientY);

  classes(id: number) {
    const { dragging } = this;
    const others = this.#ids().filter((other) => other !== dragging?.id);
    return {
      dragged: dragging?.id === id,
      before: !!dragging && others[dragging.index] === id,
      after: !!dragging && dragging.index >= others.length && others.at(-1) === id,
    };
  }

  press(event: PointerEvent, id: number) {
    if (event.button === 0) this.#pressed = { id, at: this.#at(event) };
  }

  move = (event: PointerEvent) => {
    // 外で放すと、放したことが届かない
    if (!(event.buttons & 1)) return this.cancel();
    const at = this.#at(event);
    if (!this.#pressed || (!this.dragging && Math.abs(at - this.#pressed.at) < DRAG)) return;
    const { id } = this.#pressed;
    (event.currentTarget as HTMLElement).setPointerCapture(event.pointerId);
    const ids = this.#ids();
    const others = [...this.#elements()].filter((_, i) => ids[i] !== id).map((el) => el.getBoundingClientRect());
    const middles = others.map((r) => (this.#axis === 'x' ? r.left + r.width / 2 : r.top + r.height / 2));
    this.dragging = { id, index: middles.filter((middle) => middle < at).length };
  };

  release = () => {
    if (this.dragging) {
      this.#drop(this.dragging.id, this.dragging.index);
      this.#dropped = true;
      setTimeout(() => (this.#dropped = false));
    }
    this.cancel();
  };

  cancel = () => {
    this.#pressed = null;
    this.dragging = null;
  };

  /** 元の場所の近くで放すと、押したことにもなる */
  swallow = (event: MouseEvent) => {
    if (this.#dropped) event.stopPropagation();
  };
}
