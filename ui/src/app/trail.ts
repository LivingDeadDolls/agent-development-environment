/** いた所（line と column は 1 から。column が 0 なら、決めない） */
export interface Spot {
  path: string;
  line: number;
  column: number;
}

/** 覚えておく数 */
const KEPT = 50;

/** 1 つのタスクで、定義や検索の結果へ移る前にいた所。前後にたどれる。 */
export class Trail {
  #past: Spot[] = [];
  #next: Spot[] = [];

  /** ほかの所へ移った。戻っていた途中なら、その先は忘れる。 */
  leave(here: Spot): void {
    this.#past = [...this.#past, here].slice(-KEPT);
    this.#next = [];
  }

  /** 1 つ前（-1）か、1 つ先（1）の所。here は、今いる所。無ければ undefined。 */
  step(by: 1 | -1, here: Spot): Spot | undefined {
    const [from, to] = by < 0 ? [this.#past, this.#next] : [this.#next, this.#past];
    const spot = from.pop();
    if (spot) to.push(here);
    return spot;
  }
}
