import { tick } from 'svelte';
import { labelOf, nameOf, panesOf, resized, sameFronts, tabName, type Content, type Front, type Group, type Heading, type Label, type Layout, type Pane, type Run, type Side, type Status } from '../domain/layout.ts';
import type { Message } from '../domain/translate.ts';
import type { LayoutPort } from '../ports/layout.ts';
import { everySecond } from './every-second.ts';
import { toMessage } from './to-message.ts';

/** 1 つのタスクの、タブと分割。ペイン 1 つがタブ 1 つで、一緒に見せるペインのまとまりがグループ。 */
export class Tabs {
  /** ペインの番号 → 中で前面にあるもの */
  #fronts = $state.raw<Record<number, Front>>({});
  /** 読み終えるまで null */
  layout = $state.raw<Layout | null>(null);
  /** タブの名前を求めるたびに、分割の木をたどり直さずに済むようにする */
  #all = $derived(this.layout?.groups.flatMap(panesOf) ?? []);
  /** 一時的に広げているペイン。ほかのペインに移るか、分割が無くなると戻る */
  zoomed = $state<number | null>(null);
  /** マウスを乗せているタブ */
  pointed = $state<number | null>(null);
  /** ドラッグしているものを、落とす所 */
  dropAt = $state.raw<{ pane: number; side: Side } | null>(null);
  /** 閉じてよいかを確かめているペインと、閉じる操作。others は、1 つを残してほかを閉じるとき。unsaved は、閉じると直しが失われるファイルで、busy は、何かが動いている。dropped は、保存せずに閉じると決めたもの */
  closing = $state.raw<{ panes: Pane[]; run: () => Promise<void>; others: boolean; unsaved: string[]; busy: boolean; dropped?: string[] } | null>(null);
  /** タブを押して選んでいる途中 */
  picking = $state(false);
  /** 確かめ終わって、閉じている途中 */
  #closingNow = false;
  readonly #task: number;
  readonly #port: LayoutPort;
  readonly #fail: (error: Message) => void;
  /** 動いているものを閉じる前に、確かめるか */
  readonly #confirms: () => boolean;
  /** 利用者が、この窓を使っているか */
  readonly #used: () => boolean;
  /** ペインのうち、閉じると直しが失われるファイル */
  readonly #unsaved: (panes: number[]) => Promise<string[]>;
  /** 保存せずに閉じたファイルを、忘れる */
  readonly #drop: (paths: string[]) => void;
  /** タブの名前の元。コマンドがエージェントならその名前と、タスクに紐付けたものの番号 */
  readonly #names: { agent: (command: string | null) => string | null; label: () => string };
  /** 頼んだ順に受け取るための列。追い越されると、古い並びに戻ってしまう */
  #turn: Promise<unknown> = Promise.resolve();

  constructor(task: number, port: LayoutPort, fail: (error: Message) => void, confirms: () => boolean, used: () => boolean, unsaved: (panes: number[]) => Promise<string[]> = async () => [], drop: (paths: string[]) => void = () => {}, names: { agent: (command: string | null) => string | null; label: () => string } = { agent: () => null, label: () => '' }) {
    this.#task = task;
    this.#port = port;
    this.#fail = fail;
    this.#confirms = confirms;
    this.#used = used;
    this.#unsaved = unsaved;
    this.#drop = drop;
    this.#names = names;
  }

  load = () => this.#change((port, task) => port.layout(task));
  /** content が無ければ、ターミナル。 */
  add = (content?: Content) => this.#change((port, task) => port.addGroup(task, content));
  /** 使っているペインを分ける。 */
  splitFocused(side: Side, content?: Content): void {
    if (this.front) void this.split(this.front.focused, side, content);
  }
  split = (pane: number, side: Side, content?: Content) => this.#change((port, task) => port.splitPane(task, pane, side, content));
  merge = (group: number, pane: number, side: Side) => this.#change((port, task) => port.mergeGroup(task, group, pane, side));
  place = (pane: number, side: Side) => this.#change((port, task) => port.placePane(task, pane, side));
  placeBeside = (pane: number, to: number, side: Side) => this.#change((port, task) => port.placePaneBeside(task, pane, to, side));
  movePane = (pane: number, index: number) => this.#change((port, task) => port.movePane(task, pane, index));
  detach = (pane: number) => this.#change((port, task) => port.detachPane(task, pane));
  focus = (pane: number) => this.#change((port, task) => port.focusPane(task, pane));
  move = (group: number, index: number) => this.#change((port, task) => port.moveGroup(task, group, index));
  equalize = () => this.#change((port, task) => port.equalizePanes(task));
  /** 名前を付ける。空なら、中身が決める名前に戻す。 */
  rename = (pane: number, title: string) => this.#change((port, task) => port.renamePane(task, pane, title));
  /** ペインが何を見せているかを変える。開き直しても残る。失敗したら、画面に出してから reject する（覚えたつもりで先へ進まないように）。 */
  setData = async (pane: number, data: unknown): Promise<void> => {
    let failed: unknown;
    await this.#change((port, task) =>
      port.setPaneData(task, pane, data).catch((e) => {
        failed = e;
        throw e;
      }),
    );
    if (failed) throw failed;
  };

  /** タブを押して選ぶ。もう使っているペインでも、キーボードを向け直す（サイドバーの検索欄から戻るとき）。 */
  async pick(pane: number): Promise<void> {
    this.picking = true;
    await this.focus(pane);
    this.picking = false;
  }

  /** 使っているペインに、キーボードを向け直す。 */
  async refocus(): Promise<void> {
    this.picking = true;
    await tick();
    this.picking = false;
  }

  /** 前に出ているグループ。 */
  get front(): Group | undefined {
    return this.layout?.groups.find((group) => group.id === this.layout?.active);
  }

  /** タブ列で隣のタブに移る。端の次は、反対の端。 */
  async step(by: 1 | -1): Promise<void> {
    const all = this.#all;
    const focused = this.front?.focused;
    const at = all.findIndex(({ id }) => id === focused);
    if (at >= 0 && all.length > 1) await this.focus(all[(at + by + all.length) % all.length]!.id);
  }

  /** タブ列の `index` 番目（0 から。負なら後ろから）のタブを選ぶ。無ければ、何もしない。 */
  async pickAt(index: number): Promise<void> {
    const pane = this.#all.at(index);
    if (pane) await this.pick(pane.id);
  }

  /** 今使っているペインを広げる。もう広げていれば、元に戻す。 */
  zoom(): void {
    this.zoomed = this.zoomed === null ? (this.front?.focused ?? null) : null;
    this.#settle();
  }

  #settle(): void {
    const { front } = this;
    if (!front || this.zoomed !== front.focused || 'pane' in front.root) this.zoomed = null;
  }

  /** タブの名前の元。 */
  label(pane: Pane): Label {
    // 閉じる確認などで、前の並びのペインが残っていることがある
    return this.#labels.get(pane) ?? labelOf(this.#baseLabel(pane), this.#all.map(this.#baseLabel));
  }

  #baseLabel = ({ id, number, title }: Pane): Label => {
    const front = this.#fronts[id];
    const command = front?.command ?? null;
    return { number, command, title: tabName(title, front, this.#names.label(), this.#names.agent(command)) };
  };

  /** 並びか前面のものが変わったら、同じ名前の中での番号をまとめて決める。 */
  #labels = $derived.by(() => {
    const labels = new Map<Pane, Label>();
    const byName = new Map<string, Label[]>();
    for (const pane of this.#all) {
      const label = this.#baseLabel(pane);
      labels.set(pane, label);
      const name = nameOf(label);
      if (!name) continue;
      const group = byName.get(name);
      if (group) group.push(label);
      else byName.set(name, [label]);
    }
    for (const group of byName.values()) {
      group.sort((a, b) => a.number - b.number);
      // labelOf と同じく、小さい番号だけを数える。同じ番号なら同じ順位
      let previous: number | undefined;
      let rank = 0;
      group.forEach((label, i) => {
        if (label.number !== previous) rank = i + 1;
        previous = label.number;
        label.number = rank;
      });
    }
    return labels;
  });

  /** ペインの中のプログラムが知らせた状態。 */
  status = (pane: Pane): Status | null => this.#fronts[pane.id]?.status ?? null;
  /** 状態の説明 */
  message = (pane: Pane): string | null => this.#fronts[pane.id]?.message ?? null;
  /** 名前の後ろに出す、外から付けた短い文字 */
  badge = (pane: Pane): string | null => this.#fronts[pane.id]?.label ?? null;

  /** 中のプログラムが付けた題 */
  title = (pane: Pane): string | null => this.#fronts[pane.id]?.title ?? null;
  /** 最後の作業 */
  run = (pane: Pane): Run | null => this.#fronts[pane.id]?.run ?? null;
  /** 中のプログラムが動き始めた時刻（秒）。分からなければ null */
  started = (pane: Pane): Promise<number | null> => this.#port.paneStarted(this.#task, pane.id).catch(() => null);
  /** 見出しに出す、外から付けた情報 */
  heading(pane: Pane): Heading | null {
    const info = this.#fronts[pane.id]?.info;
    return info ? JSON.parse(info) : null;
  }
  /** 中のプログラムが今いるフォルダの名前。分からなければ null */
  folder = (pane: Pane): Promise<string | null> => this.#port.paneFolder(this.#task, pane.id).catch(() => null);

  /** 利用者が見ているペイン。ダイアログを出している間は、後ろを見ていない。 */
  get #seen(): number[] {
    if (!this.front || !this.#used() || document.querySelector('dialog[open]')) return [];
    return this.zoomed === null ? panesOf(this.front).map(({ id }) => id) : [this.zoomed];
  }

  /** ペインの中で前面にあるものを、読み続ける。返した口で止める。 */
  watchFronts = (): (() => void) =>
    everySecond(async () => {
      const panes = this.#all.map((pane) => pane.id);
      // 名前と印が出ないだけなので、失敗は知らせない。つながらないことは、ターミナルの側が知らせる
      const fronts = await this.#port.paneFronts(this.#task, panes, this.#seen).catch(() => null);
      // 見たことは毎回伝え、表示が変わったときだけタブ列を描き直す
      if (fronts && !sameFronts(this.#fronts, panes, fronts)) this.#fronts = Object.fromEntries(panes.map((pane, i) => [pane, fronts[i]]));
    });

  closeGroup = (group: Group): Promise<void> => this.#closeAll(panesOf(group));

  closePane = (pane: Pane): Promise<void> => this.#ask([pane], () => this.#closeNow(pane.id));

  /** このペインを残して、ほかのペインを全部閉じる。 */
  closeOthers = (pane: Pane): Promise<void> =>
    this.#closeAll(
      this.#all.filter(({ id }) => id !== pane.id),
      true,
    );

  /** 並びは、閉じ終わってから 1 度だけ変える。確かめている間に開いたものは閉じない。終わったものを閉じても、何も起きない。 */
  #closeAll(panes: Pane[], others = false): Promise<void> {
    const run = () =>
      this.#change(async (port, task) => {
        if (panes.length > 1) {
          const closed = await port.closePanesTogether(task, panes.map(({ id }) => id));
          if (closed) return closed;
        }
        for (const { id } of panes) await port.closePane(task, id);
        return port.layout(task);
      });
    return this.#ask(panes, run, others);
  }

  /** 今使っているペインを閉じる。 */
  async closeFocused(): Promise<void> {
    const { front } = this;
    const pane = front && panesOf(front).find(({ id }) => id === front.focused);
    if (pane) await this.closePane(pane);
  }

  /** 閉じる。何かが動いている途中か、保存していない直しがあれば、先に確かめる（closing に入る）。動いているものは、設定で、確かめずに閉じる。 */
  async #ask(panes: Pane[], run: () => Promise<void>, others = false): Promise<void> {
    try {
      const ids = panes.map(({ id }) => id);
      const busy = this.#confirms() && (await this.#port.panesBusy(this.#task, ids));
      const unsaved = await this.#unsaved(ids);
      if (busy || unsaved.length) this.closing = { panes, run, others, unsaved, busy };
      else await run();
    } catch (e) {
      this.#fail(toMessage(e));
    }
  }

  /** 直しを、保存したか、捨てると決めた（dropped）。何かが動いていれば、続けて確かめる。 */
  unsavedDone = async (dropped: string[]): Promise<void> => {
    if (!this.closing) return;
    this.closing = { ...this.closing, dropped, ...(this.closing.busy && { unsaved: [] }) };
    if (!this.closing.busy) await this.closeAsked();
  };

  /** 確かめているものを閉じる。 */
  closeAsked = async (): Promise<void> => {
    this.#closingNow = true;
    // 閉じる前に忘れると、閉じられなかったときに、直しが失われる
    const dropped = this.closing?.dropped ?? [];
    await this.closing?.run();
    this.#drop(dropped);
    this.#closingNow = false;
  };

  /** 中身が自分で終わったペインを、確かめずに閉じる。 */
  async exited(pane: number): Promise<void> {
    // 確かめている間に終わったものは、もう数えない。閉じている途中のダイアログは、自分で閉じる
    if (this.closing && !this.#closingNow) {
      const panes = this.closing.panes.filter(({ id }) => id !== pane);
      this.closing = panes.length ? { ...this.closing, panes } : null;
    }
    await this.#closeNow(pane);
  }

  #closeNow = (pane: number) => this.#change((port, task) => port.closePane(task, pane));

  /** 境目を動かしている間は画面だけを変え、放したら保存する。 */
  drag(split: number, ratio: number): void {
    const { layout, front } = this;
    if (layout && front) this.layout = { ...layout, groups: layout.groups.map((group) => (group === front ? { ...group, root: resized(group.root, split, ratio) } : group)) };
  }
  drop = (split: number, ratio: number) => this.#change((port, task) => port.resizeSplit(task, split, ratio));

  #change(act: (port: LayoutPort, task: number) => Promise<Layout>): Promise<void> {
    const done = this.#turn.then(async () => {
      try {
        this.layout = await act(this.#port, this.#task);
      } catch (e) {
        this.#fail(toMessage(e));
        // 途中まで変わっていることがある（一部だけ閉じたなど）
        this.layout = await this.#port.layout(this.#task).catch(() => this.layout);
      }
      this.#settle();
    });
    this.#turn = done;
    return done;
  }
}
