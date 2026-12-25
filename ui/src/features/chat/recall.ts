import type { Numbered } from '../../domain/chat.ts';

/** やり取りの番号より、必ず大きい数（Rust の u32 の上限） */
const LATEST = 0xffff_ffff;

/** 前に送った指示を、新しいほうから順にたどる。古いものは、たどるときに読む。 */
export class Recall {
  /** 新しい順 */
  #past: string[] = [];
  #before = LATEST;
  #more = true;
  #at = -1;
  readonly #load: (before: number) => Promise<Numbered[]>;

  constructor(load: (before: number) => Promise<Numbered[]>) {
    this.#load = load;
  }

  /** 今出しているものから、変えていない */
  shows = (text: string): boolean => this.#at >= 0 && this.#past[this.#at] === text;

  /** 1 つ古い（up）か新しい指示。もう無ければ null、一番新しいものより先は、空。 */
  async step(up: boolean): Promise<string | null> {
    const next = this.#at + (up ? 1 : -1);
    if (next < -1) return null;
    while (next >= this.#past.length && this.#more) await this.#read();
    if (next >= this.#past.length) return null;
    this.#at = next;
    return this.#past[next] ?? '';
  }

  async #read(): Promise<void> {
    const items = await this.#load(this.#before);
    this.#before = items[0]?.number ?? 0;
    this.#more = items.length > 0;
    for (const { item } of items.toReversed()) {
      // 同じものを続けて送っていれば、1 つにする
      if (item.type === 'user' && item.text && item.text !== this.#past.at(-1)) this.#past.push(item.text);
    }
  }

  /** 新しく送った。初めからたどり直す。 */
  reset(): void {
    [this.#past, this.#before, this.#more, this.#at] = [[], LATEST, true, -1];
  }
}
