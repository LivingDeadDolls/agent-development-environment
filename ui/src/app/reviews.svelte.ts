import type { Recipient, Review, ReviewAct } from '../domain/review.ts';
import type { Message } from '../domain/translate.ts';
import type { ReviewPort } from '../ports/review.ts';
import { toMessage } from './to-message.ts';

/** 打ち終わってから、保存するまでの時間（ミリ秒） */
const SETTLE = 500;

/** 1 つのタスクの、レビューの記録。 */
export class TaskReview {
  /** 読み終えるまでは空 */
  now = $state.raw<Review>({ base: null, branch: null, draft: '', viewed: [], notes: [] });
  readonly task: number;
  readonly port: ReviewPort;
  /** 初めに読み終えた */
  readonly ready: Promise<void>;
  readonly #fail: (error: Message) => void;
  #timer = 0;
  /** 読むのを頼んだ回数と、そのうち、画面に出しているもの */
  #asked = 0;
  #shown = 0;

  constructor(task: number, port: ReviewPort, fail: (error: Message) => void) {
    this.task = task;
    this.port = port;
    this.#fail = fail;
    this.ready = this.load();
  }

  async load(): Promise<void> {
    const turn = ++this.#asked;
    try {
      const now = await this.port.read(this.task);
      // 先に頼んだものが、後から届くことがある。付けたばかりの印やメモを、消えたように見せない
      if (turn < this.#shown) return;
      this.#shown = turn;
      this.now = now;
    } catch (e) {
      this.#fail(toMessage(e));
    }
  }

  /** 変えて、読み直す。できなければ、理由の Message で reject する。 */
  async must(act: ReviewAct): Promise<void> {
    await this.port.act(this.task, act);
    await this.load();
  }

  /** 変えて、読み直す。できなければ false で、理由は、ほかの失敗と同じ所に出る。 */
  async act(act: ReviewAct): Promise<boolean> {
    try {
      await this.must(act);
      return true;
    } catch (e) {
      this.#fail(toMessage(e));
      return false;
    }
  }

  /** 打ちかけのコミットメッセージを、開き直しても残るように保存する。 */
  keep(draft: string): void {
    clearTimeout(this.#timer);
    if (draft !== this.now.draft) this.#timer = window.setTimeout(() => void this.act({ do: 'draft', text: draft }), SETTLE);
  }

  /** まだ渡していないメモを、まとめて渡す。text があれば、代わりにその指示を渡す。 */
  async send(to: Recipient, text?: string): Promise<void> {
    try {
      await (text === undefined ? this.port.send(this.task, to) : this.port.ask(this.task, to, text));
    } catch (e) {
      this.#fail(toMessage(e));
    }
    await this.load();
  }
}

/** タスクの、レビューの記録。 */
export class ReviewStore {
  readonly #port: ReviewPort;
  readonly #fail: (error: Message) => void;
  readonly #tasks = new Map<number, TaskReview>();

  constructor(port: ReviewPort, fail: (error: Message) => void) {
    this.#port = port;
    this.#fail = fail;
  }

  of(task: number): TaskReview {
    const review = this.#tasks.get(task) ?? new TaskReview(task, this.#port, this.#fail);
    this.#tasks.set(task, review);
    return review;
  }

  /** 画面の外（CLI など）から変わった。 */
  changed(task: number): void {
    void this.#tasks.get(task)?.load();
  }
}
