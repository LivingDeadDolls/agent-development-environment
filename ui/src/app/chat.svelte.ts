import type { Change, Item, Numbered, View } from '../domain/chat.ts';
import type { Message } from '../domain/translate.ts';
import type { ChatPort } from '../ports/chat.ts';
import { Draft, written } from './draft.svelte.ts';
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

/** 画面に出している 1 つの会話。やり取りの持ち主は core で、ここは写しを持つ。 */
export class Chat {
  readonly id: number;
  readonly port: ChatPort;
  readonly draft: Draft;
  /** 届くまで null */
  view = $state.raw<View | null>(null);
  /** 番号の順。古いものは、さかのぼったときに読む */
  entries = $state.raw<Entry[]>([]);
  /** 操作の失敗。入力欄の上に出す */
  error = $state.raw<Message | null>(null);
  /** もっと古いものがある */
  more = $state(false);
  #reading = false;
  #left = false;
  #leave = () => {};

  constructor(id: number, port: ChatPort) {
    this.id = id;
    this.port = port;
    this.draft = new Draft(id, port, (error) => (this.error = error));
  }

  /** 会話に付く。返した口で外す。 */
  open(): () => void {
    const listen = () => this.port.listen(this.id, (change) => this.#hear(change));
    written(this.id).then(listen).then(
      (leave) => (this.#left ? leave() : (this.#leave = leave)),
      (e) => (this.error = toMessage(e)),
    );
    return () => {
      this.draft.flush();
      this.#left = true;
      this.#leave();
    };
  }

  #hear(change: Change): void {
    if ('start' in change) {
      this.view = change.start.view;
      this.entries = change.start.items.map((one) => new Entry(one));
      this.draft.start(change.start.draft);
      this.draft.commands = change.start.commands;
      this.#mark();
    } else if ('view' in change) this.view = change.view;
    else if ('commands' in change) this.draft.commands = change.commands;
    else if ('insert' in change) this.draft.insert(change.insert);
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

  /** 古いやり取りを、上に足す。読んでいる途中なら、何もしない。 */
  async older(): Promise<void> {
    if (this.#reading || !this.more) return;
    this.#reading = true;
    try {
      const items = await this.port.items(this.id, this.entries[0]!.number);
      this.entries = [...items.map((one) => new Entry(one)), ...this.entries];
      this.more = items.length > 0 && items[0]!.number > 1;
    } catch (e) {
      this.more = false;
      this.error = toMessage(e);
    }
    this.#reading = false;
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
  send = () => {
    this.error = null;
    return this.draft.send();
  };
  detach = (id: number) => this.#attempt(() => this.port.detach(this.id, id));
  answerSecret = (id: number, value: string | null) => this.#attempt(() => this.port.answerSecret(this.id, id, value));
  answer = (number: number, answer: unknown) => this.#attempt(() => this.port.answer(this.id, number, answer));
  choose = (option: string, value: string | boolean) => this.#attempt(() => this.port.choose(this.id, option, value));

  /** 止める。送っていなかった指示を返す。 */
  async stop(): Promise<string[]> {
    let waiting: string[] = [];
    await this.#attempt(async () => (waiting = await this.port.stop(this.id)));
    return waiting;
  }
}
