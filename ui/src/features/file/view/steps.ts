/** 元に戻せる回数 */
const BACK = 100;

/**
 * 直す前に戻すための控え。
 * 間に、ほかの変更（エージェントの書き換えなど）が入ったら、その前には戻さない。戻すと、その変更ごと消える。
 */
export class Steps {
  #past: { before: string; after: string }[] = [];

  /** before を after に直した。after を返す。again なら、1 つ前の続きとして、まとめて戻す。 */
  take(before: string, after: string, again = false): string {
    const last = this.#past.at(-1);
    if (last && last.after !== before) this.#past = [];
    else if (last && again) {
      last.after = after;
      return after;
    }
    this.#past = [...this.#past, { before, after }].slice(-BACK);
    return after;
  }

  /** now の 1 つ前の中身。戻せなければ null。 */
  back(now: string): string | null {
    const last = this.#past.pop();
    if (last?.after === now) return last.before;
    this.#past = [];
    return null;
  }
}
