import { foundIn, patternOf, type Found } from '../domain/chat-find.ts';
import type { Chat } from './chat.svelte.ts';
import { toMessage } from './to-message.ts';

/** 打つ手が止まってから、探すまで（ミリ秒） */
const PAUSE = 150;
/** core が 1 回に返す、やり取りの数の上限（crates/app-core/src/chats.rs の FOUND） */
const MOST = 1000;

/** 会話の中の検索。まだ読んでいない古いものと、閉じてある作業の中も探す。 */
export class ChatFind {
  /** 合った所。古い順 */
  found = $state.raw<Found[]>([]);
  /** 今いる所（found の番号） */
  at = $state(0);
  /** 多すぎて、古いほうは数えていない */
  more = $state(false);
  pattern = $state.raw<RegExp | null>(null);
  #text = '';
  /** 探したときの、最後のやり取り */
  #last = 0;
  #turn = 0;
  readonly #chat: Chat;

  constructor(chat: Chat) {
    this.#chat = chat;
  }

  get now(): Found | undefined {
    return this.found[this.at];
  }

  /** 探して、一番新しいものを今いる所にする。同じ文字なら、前後に移る。見つかれば true。 */
  async find(text: string, direction: 'older' | 'newer'): Promise<boolean> {
    const again = text === this.#text;
    if ((!again || this.#last !== this.#newest) && !(await this.#search(text))) return false;
    if (again && this.found.length) this.at = (this.at + (direction === 'older' ? -1 : 1) + this.found.length) % this.found.length;
    return !!this.now;
  }

  get #newest(): number {
    return this.#chat.entries.at(-1)?.number ?? 0;
  }

  /** 待つ間に打ち直されていれば、false。 */
  async #search(text: string): Promise<boolean> {
    const turn = ++this.#turn;
    const [before, typed] = [this.now, text !== this.#text];
    this.#text = text;
    const pattern = patternOf(text);
    if (typed && pattern) await new Promise((done) => setTimeout(done, PAUSE));
    if (turn !== this.#turn) return false;
    this.#last = this.#newest;
    try {
      const items = pattern ? await this.#chat.port.find(this.#chat.id, text) : [];
      if (turn !== this.#turn) return false;
      this.found = pattern ? foundIn(items, pattern) : [];
      this.more = items.length === MOST;
      this.pattern = pattern;
      // やり取りが増えて探し直したときは、今いる所のまま
      const same = typed || !before ? -1 : this.found.findIndex(({ number, place }) => number === before.number && place === before.place);
      this.at = same < 0 ? Math.max(0, this.found.length - 1) : same;
      return true;
    } catch (e) {
      this.#chat.error = toMessage(e);
      return false;
    }
  }
}
