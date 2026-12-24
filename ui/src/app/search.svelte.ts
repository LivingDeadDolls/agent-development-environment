import { resultRows, type Hits, type ResultRow, type SearchQuery } from '../domain/find.ts';
import type { Message } from '../domain/translate.ts';
import type { FindPort } from '../ports/find.ts';
import { lasting } from './lasting.svelte.ts';
import { toMessage } from './to-message.ts';

/** 打つ手が止まってから、探し始めるまで（ミリ秒） */
const PAUSE = 250;

const everything: SearchQuery = { text: '', exact: false, word: false, regex: false, include: '', exclude: '', folder: '', ignored: false };

/** 1 つのタスクの、ファイルの中身の検索。サイドパネルをしまっても、別のタスクへ移っても、結果は残る。 */
export class Search {
  query: SearchQuery = $state({ ...everything });
  #files = $state.raw<Hits[]>([]);
  #names = $state.raw<string[]>([]);
  #closed = $state.raw<ReadonlySet<string>>(new Set());
  rows: ResultRow[] = $derived(resultRows(this.#names, this.#files, this.#closed));
  /** 合った行の数と、ファイルの数 */
  count = $derived({ lines: this.#files.reduce((all, { hits }) => all + hits.length, 0), files: this.#files.length });
  running = $state(false);
  /** 一度でも探し終えた（まだなら「見つかりません」と出さない） */
  done = $state(false);
  /** 多すぎて、途中でやめた */
  more = $state(false);
  error = $state.raw<Message | null>(null);
  /** 選んでいる行の番号 */
  current = $state(-1);
  readonly #task: number;
  readonly #port: FindPort;
  #timer = 0;
  #turn = 0;

  constructor(task: number, port: FindPort) {
    this.#task = task;
    this.#port = port;
  }

  /** 探し方を変えた。打つ手が止まったら、探し直す。 */
  change(change: Partial<SearchQuery>): void {
    Object.assign(this.query, change);
    clearTimeout(this.#timer);
    this.#timer = window.setTimeout(() => void this.run(), PAUSE);
  }

  /** 今すぐ探し直す。 */
  async run(): Promise<void> {
    clearTimeout(this.#timer);
    const turn = ++this.#turn;
    const now = () => turn === this.#turn;
    // 前の結果は、次の結果が届くまで出しておく（打つたびに、ちらつかないように）
    let found: Hits[] = [];
    const show = (files: Hits[]) => {
      if (!found.length) this.current = -1;
      this.#files = found = [...found, ...files];
    };
    this.error = null;
    if (!this.query.text) {
      this.#port.stop();
      [this.#names, this.running, this.done, this.more] = [[], false, false, false];
      return show([]);
    }
    this.running = true;
    try {
      const { names, more } = await this.#port.contents(this.#task, { ...this.query }, (files) => now() && show(files));
      if (!now()) return;
      if (!found.length) show([]);
      [this.#names, this.more, this.done] = [names, more, true];
    } catch (e) {
      if (!now()) return;
      this.error = toMessage(e);
      [this.#names, this.done] = [[], false];
      show([]);
    }
    this.running = false;
  }

  /** ファイルの見出しを開く、開いていれば閉じる。 */
  toggle(path: string): void {
    const closed = new Set(this.#closed);
    if (!closed.delete(path)) closed.add(path);
    this.#closed = closed;
  }
}

export class Searches {
  readonly port: FindPort;
  readonly #all = new Map<number, Search>();

  constructor(port: FindPort) {
    this.port = port;
  }

  of(task: number): Search {
    const search = this.#all.get(task) ?? lasting(() => new Search(task, this.port));
    this.#all.set(task, search);
    return search;
  }
}
