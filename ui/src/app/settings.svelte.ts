import type { Config } from '../domain/config.ts';
import type { Message } from '../domain/translate.ts';
import type { ConfigPort } from '../ports/config.ts';
import { toMessage } from './to-message.ts';

/** 設定。変えると、保存してから画面に反映する。 */
export class Settings {
  /** 描く前に load で入る */
  config = $state.raw() as Config;
  /** 最後の読み書きの失敗 */
  error = $state.raw<Message | null>(null);
  readonly #port: ConfigPort;
  /** 頼んだ順に保存するための列 */
  #turn: Promise<void> = Promise.resolve();

  constructor(port: ConfigPort) {
    this.#port = port;
  }

  async load(): Promise<void> {
    ({ config: this.config, error: this.error } = await this.#port.load());
  }

  set<S extends keyof Config>(section: S, change: Partial<Config[S]>): Promise<void> {
    this.#turn = this.#turn.then(async () => {
      try {
        this.config = await this.#port.save({ ...this.config, [section]: { ...this.config[section], ...change } });
        this.error = null;
      } catch (e) {
        this.error = toMessage(e);
      }
    });
    return this.#turn;
  }
}
