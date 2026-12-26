import { createFormat, type Format } from '../domain/translate.ts';
import type { HostPort } from '../ports/host.ts';

/** 画面の文。言語が変わったら load で読み直す。出ている文も、開き直さずに替わる。 */
export class Words {
  locale = $state('');
  /** 描く前に load で入る */
  #format = $state.raw() as Format;
  readonly #host: Pick<HostPort, 'messages'>;

  constructor(host: Pick<HostPort, 'messages'>) {
    this.#host = host;
  }

  readonly format: Format = (key, args) => this.#format(key, args);

  async load(): Promise<void> {
    const table = await this.#host.messages();
    document.documentElement.lang = this.locale = table.locale;
    this.#format = createFormat(table);
  }
}
