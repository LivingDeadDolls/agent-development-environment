import type { Change, Item, Numbered, View } from '../domain/chat.ts';
import type { Message } from '../domain/translate.ts';
import type { ChatPort } from '../ports/chat.ts';
import { toMessage } from './to-message.ts';

/** やり取り 1 つ。 */
export class Entry {
  readonly number: number;
  item: Item;
  /** 発言と、考えている内容の文。書かれるそばから伸びる。item とは分けて持つ（伸びるたびに、並べ直さないように） */
  text: string;
  /** 変わった回数。道具の中身は別に読むので、開いている間に変わったと分かるように */
  changes = $state(0);

  constructor({ number, item }: Numbered) {
    this.number = number;
    this.item = $state.raw(item);
    this.text = $state('text' in item ? item.text : '');
  }

  replace(item: Item): void {
    this.item = item;
    if ('text' in item) this.text = item.text;
    this.changes++;
  }
}

/** 待たせた指示の、直しかけの文（会話ごと）。ほかのタブへ移ると画面は消えるので、戻ったときに続きを直せるように */
const edits = new Map<number, { waiting: number; text: string }>();

/** 画面に出している 1 つの会話。やり取りの持ち主は core で、ここは写しを持つ。 */
export class Chat {
  readonly id: number;
  readonly port: ChatPort;
  /** 届くまで null */
  view = $state.raw<View | null>(null);
  /** 番号の順。古いものは、さかのぼったときに読む */
  entries = $state.raw<Entry[]>([]);
  /** 操作の失敗。入力欄の上に出す */
  error = $state.raw<Message | null>(null);
  /** もっと古いものがある */
  more = $state(false);
  /** 探して見つけたもの。閉じてあるまとまりの中でも、開いて見せる */
  shown = $state.raw<{ number: number } | null>(null);
  #reading: Promise<void> | null = null;
  #left = false;
  #leave = () => {};

  constructor(id: number, port: ChatPort) {
    this.id = id;
    this.port = port;
  }

  /** 会話に付く。返した口で外す。 */
  open(): () => void {
    this.port.listen(this.id, (change) => this.#hear(change)).then(
      (leave) => (this.#left ? leave() : (this.#leave = leave)),
      (e) => (this.error = toMessage(e)),
    );
    return () => {
      this.#left = true;
      this.#leave();
    };
  }

  #hear(change: Change): void {
    if ('start' in change) {
      this.view = change.start.view;
      this.entries = change.start.items.map((one) => new Entry(one));
      this.#mark();
    } else if ('view' in change) this.view = change.view;
    else if ('text' in change) {
      const entry = this.#find(change.text.number);
      if (entry) entry.text += change.text.text;
    } else {
      const entry = this.#find(change.item.number);
      if (entry) entry.replace(change.item.item);
      // まだ読んでいない古いものが変わっただけなら、読んだときに分かる
      else if (change.item.number > (this.entries.at(-1)?.number ?? 0)) this.entries = [...this.entries, new Entry(change.item)];
    }
  }

  /** 変わるのは、ほとんどが終わりのほうのもの。 */
  #find = (number: number): Entry | undefined => this.entries.findLast((entry) => entry.number === number);

  #mark(): void {
    this.more = (this.entries[0]?.number ?? 1) > 1;
  }

  item = (number: number): Item | undefined => this.#find(number)?.item;

  /** 古いやり取りを、上に足す。読んでいる途中なら、それが終わるのを待つ。 */
  older(): Promise<void> {
    if (!this.more) return Promise.resolve();
    return (this.#reading ??= this.#read(Infinity).finally(() => (this.#reading = null)));
  }

  /** until 番が入るまで、さかのぼって読む。 */
  async reach(until: number): Promise<void> {
    // 待っている間に、ほかの所が読み始めることがある。同じものを 2 回足さない
    while (this.#reading) await this.#reading;
    if (this.more && this.entries[0]!.number > until) await (this.#reading = this.#read(until).finally(() => (this.#reading = null)));
  }

  /** 1 画面分か、until 番が入るまで読んで、まとめて足す。 */
  async #read(until: number): Promise<void> {
    const pages: Numbered[][] = [];
    try {
      for (let before = this.entries[0]!.number; ; before = pages.at(-1)![0]!.number) {
        const page = await this.port.items(this.id, before);
        if (page.length) pages.push(page);
        this.more = page.length > 0 && page[0]!.number > 1;
        if (!this.more || page[0]!.number <= until) break;
      }
    } catch (e) {
      this.more = false;
      this.error = toMessage(e);
    }
    this.entries = [...pages.toReversed().flat().map((one) => new Entry(one)), ...this.entries];
  }

  /** 失敗したら画面に出し、false を返す。 */
  async #attempt(act: () => Promise<unknown>): Promise<boolean> {
    this.error = null;
    try {
      await act();
      return true;
    } catch (e) {
      this.error = toMessage(e);
      return false;
    }
  }

  wake = () => this.#attempt(() => this.port.wake(this.id));
  setUp = () => this.#attempt(() => this.port.setUp(this.id));
  send = (text: string) => this.#attempt(() => this.port.send(this.id, text));
  sendNow = (text: string) => this.#attempt(() => this.port.sendNow(this.id, text));
  sendInstead = (number: number, text: string) => this.#attempt(() => this.port.sendInstead(this.id, number, text));
  requeue = (waiting: number, change: Parameters<ChatPort['requeue']>[2]) => this.#attempt(() => this.port.requeue(this.id, waiting, change));
  unqueue = (waiting: number) => this.#attempt(() => this.port.unqueue(this.id, waiting));
  hold = (waiting: number | null) => this.#attempt(() => this.port.hold(this.id, waiting));
  resume = () => this.#attempt(() => this.port.resume(this.id));
  /** 分岐した会話を、前に出す。 */
  fork = (number: number) => this.#attempt(async () => this.port.show(await this.port.fork(this.id, number)));
  show = (chat: number) => this.#attempt(() => this.port.show(chat));
  compact = () => this.#attempt(() => this.port.compact(this.id));
  clear = () => this.#attempt(() => this.port.clear(this.id));
  restart = () => this.#attempt(() => this.port.restart(this.id));
  answer = (number: number, answer: unknown) => this.#attempt(() => this.port.answer(this.id, number, answer));
  choose = (option: string, value: string | boolean) => this.#attempt(() => this.port.choose(this.id, option, value));

  /** 待っている指示 1 つの、直しかけの文。まだ直していなければ、元の文 */
  edited(waiting: number, text: string): string {
    const now = edits.get(this.id);
    return now?.waiting === waiting ? now.text : text;
  }
  keepEdit = (waiting: number, text: string) => void edits.set(this.id, { waiting, text });

  /** 待っている指示を直し始める。ほかのものを直しかけていたら、そこまでを保存する。null なら、直すのをやめる。 */
  async edit(waiting: number | null): Promise<void> {
    const now = edits.get(this.id);
    if (waiting !== null && now && now.waiting === this.view?.held && now.text.trim()) await this.requeue(now.waiting, { text: now.text });
    edits.delete(this.id);
    await this.hold(waiting);
  }

  /** 直した文を保存する。 */
  async saveEdit(waiting: number, text: string): Promise<void> {
    if (await this.requeue(waiting, { text })) edits.delete(this.id);
  }

  /** 止める。送っていなかった指示を返す。直しかけのものは、直した文を返す。 */
  async stop(): Promise<string[]> {
    let waiting: string[] = [];
    const queue = this.view?.queue ?? [];
    await this.#attempt(async () => (waiting = await this.port.stop(this.id)));
    if (waiting.length !== queue.length) return waiting;
    return waiting.map((text, i) => this.edited(queue[i]!.id, text));
  }
}
