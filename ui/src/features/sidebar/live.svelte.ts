import { everySecond } from '../../app/every-second.ts';
import type { Plugins } from '../../app/plugins.svelte.ts';
import type { Workspace } from '../../app/workspace.svelte.ts';
import { mostUrgent, type Active, type Status } from '../../domain/layout.ts';
import type { PluginCard } from '../../domain/plugin.ts';
import type { CardItem, Port, Task } from '../../domain/workspace.ts';
import type { LayoutPort } from '../../ports/layout.ts';

/** ブランチとポートを、出している間に確かめ直す間隔（ミリ秒） */
const SLOWLY = 5000;

function byTask<T extends { task: number }>(all: T[]): ReadonlyMap<number, T[]> {
  const found = new Map<number, T[]>();
  for (const one of all) found.set(one.task, [...(found.get(one.task) ?? []), one]);
  return found;
}

/** 一覧に出す、タスクの中のこと（動いているもの・ブランチ・ポート・プラグインの札）。確かめ直すのは、窓が見えている間だけ。 */
export class Live {
  /** 今の時刻（UNIX 秒）。1 分ごとに変わる */
  now = $state(0);
  /** 1 つを詳しく見ている間は、カードに出さないものも確かめる */
  detailed = false;
  #active = $state.raw<Active[]>([]);
  #branches = $state.raw<ReadonlyMap<number, string>>(new Map());
  #ports = $state.raw<Port[]>([]);
  /** プラグイン → カードに足すもの */
  #cards = $state.raw<Record<string, PluginCard[]>>({});
  /** プラグイン → 次に聞く時刻 */
  readonly #turns = new Map<string, number>();
  /** 前に確かめたものと、次に確かめる時刻 */
  #slow = { wants: '', next: 0 };
  readonly #layouts: Pick<LayoutPort, 'active'>;
  readonly #workspace: Workspace;
  readonly #plugins: Plugins;

  constructor(layouts: Pick<LayoutPort, 'active'>, workspace: Workspace, plugins: Plugins) {
    this.#layouts = layouts;
    this.#workspace = workspace;
    this.#plugins = plugins;
  }

  readonly #inside = $derived.by(() => byTask(this.#active));
  readonly #open = $derived.by(() => byTask(this.#ports));
  readonly #added = $derived.by(() => byTask(this.#plugins.carding.flatMap(({ id }) => this.#cards[id] ?? [])));

  /** 確かめ続ける。返した口で止める。 */
  watch(): () => void {
    const stops = [everySecond(this.look), everySecond(this.lookSlowly)];
    return () => stops.forEach((stop) => stop());
  }

  look = async (): Promise<void> => {
    this.now = Math.floor(Date.now() / 60_000) * 60;
    if (this.#wants('plugins')) this.#askCards();
    // 印が出ないだけなので、失敗は知らせない。下のものも同じ
    const found = await this.#layouts.active().catch(() => []);
    // 変わっていなければ、描き直さない
    if (JSON.stringify(found) !== JSON.stringify(this.#active)) this.#active = found;
  };

  /** 調べるのに時間のかかるもの。出すものだけを確かめる。 */
  lookSlowly = async (): Promise<void> => {
    const [branch, ports] = (['branch', 'ports'] as const).map((item) => this.detailed || this.#wants(item));
    const wants = `${branch} ${ports}`;
    if (wants === this.#slow.wants && Date.now() < this.#slow.next) return;
    this.#slow = { wants, next: Date.now() + SLOWLY };
    const [branches, open] = await Promise.all([branch ? this.#workspace.taskBranches().catch(() => []) : [], ports ? this.#workspace.ports().catch(() => []) : []]);
    this.#branches = new Map(branches);
    if (JSON.stringify(open) !== JSON.stringify(this.#ports)) this.#ports = open;
  };

  #wants(item: CardItem): boolean {
    const { hidden, compact, items } = this.#workspace.view.now;
    return !hidden && !compact && items.includes(item);
  }

  #askCards(): void {
    for (const { id, cards } of this.#plugins.carding) {
      if (Date.now() < (this.#turns.get(id) ?? 0)) continue;
      this.#turns.set(id, Infinity);
      // うまく動かない理由は、CLI の plugin cards で分かる
      const asked = this.#plugins.port.cards(id).catch(() => []);
      void asked.then((found) => {
        this.#cards = { ...this.#cards, [id]: found };
        this.#turns.set(id, Date.now() + cards!.every * 1000);
      });
    }
  }

  /** 作業の状態の印。開いているタスクの完了とエラーは、タブの側だけに出す（見ている目の前で終わったものが、一瞬だけ出ないように） */
  statusOf = (tasks: number[]): Status | null =>
    mostUrgent(tasks.flatMap((id) => (this.#inside.get(id) ?? []).flatMap(({ status }) => (status && (id !== this.#workspace.task || status === 'working' || status === 'blocked') ? status : []))));

  /** 中で動いているものの名前 */
  programsOf = (tasks: number[]): string[] => [...new Set(tasks.flatMap((id) => (this.#inside.get(id) ?? []).flatMap((one) => this.nameOf(one) ?? [])))];

  /** 中のエージェント。状態を知らせているものと、プラグインが受け持つもの。ペインの番号が 0 のものは、タスクを用意している途中の印 */
  agentsOf = (task: number): Active[] => (this.#inside.get(task) ?? []).filter((one) => one.pane && (one.status || one.agent || this.iconOf(one)));

  /** 会話の相手のプラグイン */
  #talking = ({ agent }: Active) => this.#plugins.all.find(({ id }) => id === agent);
  nameOf = (one: Active): string | null => one.command ?? this.#talking(one)?.name ?? null;
  iconOf = (one: Active): string | null => (one.agent ? (this.#talking(one)?.icon ?? null) : this.#plugins.iconOf(one.command));

  /** 未読か、まだ見ていない結果がある */
  isNew = ({ id, unread }: Task): boolean => unread || ['done', 'error'].includes(this.statusOf([id]) ?? '');
  isRunning = ({ id }: Task): boolean => this.#inside.has(id);

  /** 確認の要る順。小さいほど先（2 までが、利用者を待っているもの） */
  urgency = (task: Task): number => {
    const status = this.statusOf([task.id]);
    if (status === 'blocked') return 0;
    if (status === 'error') return 1;
    return this.isNew(task) ? 2 : status ? 3 : 4;
  };

  branchOf = (task: number): string | undefined => this.#branches.get(task);
  portsOf = (task: number): Port[] => this.#open.get(task) ?? [];
  cardsOf = (task: number): PluginCard[] => this.#added.get(task) ?? [];
}
