import { message, type Message } from '../domain/translate.ts';
import type { UpdatePort } from '../ports/update.ts';
import { toMessage } from './to-message.ts';

/** 新しい版。入れ替えるのは、利用者が押したときだけ。 */
export class Updates {
  /** 確かめられるビルドか */
  possible = $state(false);
  checking = $state(false);
  /** 見つかった新しい版 */
  found = $state<string | null>(null);
  /** 「確認」を押して、見つからなかったときの結果（最新か、確かめられなかった理由） */
  result = $state.raw<Message | null>(null);
  /** 入れ替えてよいかを聞いている */
  asking = $state(false);
  /** 右下の知らせを閉じた */
  dismissed = $state(false);
  readonly port: UpdatePort;

  constructor(port: UpdatePort) {
    this.port = port;
  }

  /** 開いたときに 1 回呼ぶ。check なら、新しい版があるかも確かめる。頼まれていないので、確かめられなくても知らせない（log.txt には残る）。 */
  async start(check: boolean): Promise<void> {
    this.possible = await this.port.possible();
    if (!this.possible || !check) return;
    await this.check();
    this.result = null;
  }

  check = async (): Promise<void> => {
    this.checking = true;
    try {
      this.found = await this.port.check();
      this.result = this.found ? null : message('update-latest');
      // 聞いている間に、取り下げられた
      if (!this.found) this.asking = false;
    } catch (e) {
      this.result = toMessage(e);
    } finally {
      this.checking = false;
    }
  };
}
