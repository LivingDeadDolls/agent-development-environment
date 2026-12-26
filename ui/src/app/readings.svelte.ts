import { isJapanese, readingsOf, type Reading } from '../domain/search.ts';
import type { HostPort } from '../ports/host.ts';

/** 一度に聞く数。たくさんあっても、聞き終えたものから見つかるように */
const PART = 500;

/** 日本語の名前の読み。macOS に聞いて、覚えておく。 */
export class Readings {
  all = $state.raw<ReadonlyMap<string, Reading>>(new Map());
  readonly #host: Pick<HostPort, 'readings'>;

  constructor(host: Pick<HostPort, 'readings'>) {
    this.#host = host;
  }

  /** まだ知らない名前の読みを聞く。聞けなくても、読みで見つからないだけなので、知らせない。 */
  async learn(texts: string[]): Promise<void> {
    const unknown = [...new Set(texts)].filter((text) => isJapanese(text) && !this.all.has(text));
    for (let i = 0; i < unknown.length; i += PART) {
      const part = unknown.slice(i, i + PART);
      const read = await this.#host.readings(part).catch(() => []);
      const next = new Map(this.all);
      readingsOf(read).forEach((reading, i) => next.set(part[i], reading));
      this.all = next;
    }
  }
}
