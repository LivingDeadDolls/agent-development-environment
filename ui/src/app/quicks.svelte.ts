import type { IconName } from '../components/icons.ts';
import { INSERT, type Quick } from '../domain/quick.ts';
import type { Translate } from '../domain/translate.ts';
import type { QuickPort } from '../ports/quick.ts';
import type { Plugins } from './plugins.svelte.ts';

/** よく使うコマンド。 */
export class Quicks {
  /** 開いているタスクで使えるもの */
  all = $state.raw<Quick[]>([]);
  /** 動かしてよいかを、利用者に確かめているもの */
  asking = $state.raw<{ task: number; quick: Quick } | null>(null);
  readonly port: QuickPort;
  #asked = 0;

  constructor(port: QuickPort) {
    this.port = port;
  }

  async load(task: number | null): Promise<void> {
    const turn = ++this.#asked;
    // メニューに出ないだけなので、知らせない。動かすときに、理由が出る
    const all = task === null ? [] : await this.port.list(task).catch(() => []);
    // 先に聞いたものが、後から届くことがある
    if (turn === this.#asked) this.all = all;
  }

  /** 動かす。まだ中身を見ていない、リポジトリのものなら、先に見てもらう（asking に入る）。 */
  async start(task: number, name: string): Promise<void> {
    // 一覧を読んだ後で、書き換わっていることがある
    const one = (await this.port.list(task)).find((one) => one.name === name);
    if (one?.problem) throw one.problem;
    if (one && !one.allowed) this.asking = { task, quick: one };
    else await this.port.run(task, name);
  }

  /** 見てもらったものを、動かしてよいことにして、動かす。 */
  allow = async (): Promise<void> => {
    const { task, quick } = this.asking!;
    await this.port.allow(task, quick);
    await this.port.run(task, quick.name);
  };
}

/** 動かし方の選択肢。now は今の値で、もう使えないもの（消したプラグインのコマンドなど）でも、そのまま並べる。 */
export function waysOf(t: Translate, { starters }: Plugins, now: string): { value: string; label: string }[] {
  const ways = [
    { value: '', label: t('quick-to-tab') },
    { value: INSERT, label: t('quick-to-insert') },
    ...starters.map(({ command, title }) => ({ value: command, label: t('quick-to-prompt', { title }) })),
  ];
  return ways.some(({ value }) => value === now) ? ways : [...ways, { value: now, label: now }];
}

/** 一覧に出すアイコン。エージェントへの指示なら、そのプラグインのもの。 */
export function quickIcon({ to, problem }: Quick, { starters }: Plugins): IconName | { image: string } {
  const image = starters.find(({ command }) => command === to)?.icon;
  return problem ? 'circle-alert' : image ? { image } : 'play';
}
