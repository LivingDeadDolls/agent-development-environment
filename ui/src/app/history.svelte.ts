import type { History } from '../domain/history.ts';
import type { Message } from '../domain/translate.ts';
import type { ChangesPort } from '../ports/changes.ts';
import { toMessage } from './to-message.ts';

/** 初めに読むコミットの数と、続きを頼むたびに、何倍にするか */
const FIRST = 300;
const TIMES = 4;

/** 1 つのタスクのコミットの履歴。別のタブに移っても、読んだものと、選んでいたものが残る。 */
export class HistoryView {
  /** まだ読んでいなければ null */
  now = $state.raw<History | null>(null);
  error = $state.raw<Message | null>(null);
  /** 選んでいるコミット */
  chosen = $state<string | null>(null);
  readonly #task: number;
  readonly #port: ChangesPort;
  #most = FIRST;
  /** 最後に頼まれたもの。どのブランチも見せるか */
  #all = false;
  #reading = false;
  /** 読んでいる間に、また頼まれた */
  #again = false;

  constructor(task: number, port: ChangesPort) {
    this.#task = task;
    this.#port = port;
  }

  /** 読み直す。読んでいる途中なら、終わってから、もう一度だけ読む（大きいリポジトリで、重ねて動かさないように）。 */
  async load(all: boolean): Promise<void> {
    this.#all = all;
    this.#again = true;
    if (this.#reading) return;
    this.#reading = true;
    while (this.#again) {
      this.#again = false;
      try {
        const now = await this.#port.history(this.#task, this.#all, this.#most);
        // 頼み直されていたら、古いもの
        if (this.#again) continue;
        if (JSON.stringify(now) !== JSON.stringify(this.now)) this.now = now;
        this.error = null;
      } catch (e) {
        this.error = toMessage(e);
      }
    }
    this.#reading = false;
  }

  /** 続きも読む。 */
  more = (): Promise<void> => {
    this.#most *= TIMES;
    return this.load(this.#all);
  };
}
