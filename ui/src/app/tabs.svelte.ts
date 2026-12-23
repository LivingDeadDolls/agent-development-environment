import { labelOf, panes, resized, type Label, type Layout, type Side, type Tab } from '../domain/layout.ts';
import type { Message } from '../domain/translate.ts';
import type { LayoutPort } from '../ports/layout.ts';
import { toMessage } from './to-message.ts';

/** 1 つのタスクの、タブと分割。 */
export class Tabs {
  /** 動いているコマンドの名前（タブの番号 → 名前） */
  #commands = $state.raw<Record<number, string | null>>({});
  /** 読み終えるまで null */
  layout = $state.raw<Layout | null>(null);
  /** 一時的に広げている区画。ほかの区画に移るか、分割が無くなると戻る */
  zoomed = $state<number | null>(null);
  /** ドラッグしているタブを、落とす所 */
  dropAt = $state.raw<{ pane: number; side: Side | null } | null>(null);
  /** 閉じてよいかを確かめているタブ */
  closing = $state.raw<Tab | null>(null);
  readonly #task: number;
  readonly #port: LayoutPort;
  readonly #fail: (error: Message) => void;
  /** 頼んだ順に受け取るための列。追い越されると、古い並びに戻ってしまう */
  #turn: Promise<unknown> = Promise.resolve();

  constructor(task: number, port: LayoutPort, fail: (error: Message) => void) {
    this.#task = task;
    this.#port = port;
    this.#fail = fail;
  }

  load = () => this.#change((port, task) => port.layout(task));
  add = (pane: number | null = null) => this.#change((port, task) => port.addTab(task, pane));
  split = (pane: number, side: Side) => this.#change((port, task) => port.splitPane(task, pane, side));
  select = (tab: number) => this.#change((port, task) => port.selectTab(task, tab));
  move = (tab: number, index: number) => this.#change((port, task) => port.moveTab(task, tab, index));

  moveTo = (tab: number, pane: number, side: Side | null) => this.#change((port, task) => port.moveTabTo(task, tab, pane, side));
  equalize = () => this.#change((port, task) => port.equalizePanes(task));

  /** 広げる。もう広げていれば、元に戻す。 */
  async zoom(pane = this.layout?.focused ?? null): Promise<void> {
    if (pane === this.zoomed) this.zoomed = null;
    else {
      const front = this.layout && panes(this.layout.root).find((p) => p.id === pane)?.active;
      if (front && pane !== this.layout?.focused) await this.select(front);
      this.zoomed = pane;
      this.#settle();
    }
  }

  #settle(): void {
    const { layout } = this;
    if (this.zoomed !== layout?.focused || panes(layout?.root ?? null).length < 2) this.zoomed = null;
  }

  get #all(): Tab[] {
    return panes(this.layout?.root ?? null).flatMap((pane) => pane.tabs);
  }

  /** タブの名前の元。 */
  label(tab: Tab): Label {
    const label = ({ id, number }: Tab) => ({ number, command: this.#commands[id] ?? null });
    return labelOf(label(tab), this.#all.map(label));
  }

  /** 動いているコマンドの名前を、窓が見えている間、1 秒ごとに読む。返した口で止める。 */
  watchCommands(): () => void {
    let timer = 0;
    let watching = true;
    const read = async () => {
      const tabs = this.#all.map((tab) => tab.id);
      // 名前が出ないだけなので、失敗は知らせない。つながらないことは、ターミナルの側が知らせる
      const names = document.hidden ? null : await this.#port.tabCommands(this.#task, tabs).catch(() => null);
      if (names) this.#commands = Object.fromEntries(tabs.map((tab, i) => [tab, names[i]]));
      if (watching) timer = window.setTimeout(read, 1000);
    };
    void read();
    return () => {
      watching = false;
      clearTimeout(timer);
    };
  }

  /** 閉じる。何かが動いている途中なら、先に確かめる（closing に入る）。 */
  async close(tab: Tab): Promise<void> {
    try {
      if (await this.#port.tabBusy(this.#task, tab.id)) this.closing = tab;
      else await this.#closeNow(tab.id);
    } catch (e) {
      this.#fail(toMessage(e));
    }
  }

  /** 確かめているタブを閉じる。 */
  closeAsked = async (): Promise<void> => {
    if (this.closing) await this.#closeNow(this.closing.id);
  };

  /** 中身が自分で終わったタブを、確かめずに閉じる。 */
  async exited(tab: number): Promise<void> {
    if (this.closing?.id === tab) this.closing = null;
    await this.#closeNow(tab);
  }

  #closeNow = (tab: number) => this.#change((port, task) => port.closeTab(task, tab));

  /** 今使っている区画の、前に出ているタブを閉じる。 */
  closeFocused(): void {
    const tab = this.focusedTab;
    if (tab) void this.close(tab);
  }

  get focusedTab(): Tab | undefined {
    const pane = this.layout && panes(this.layout.root).find((p) => p.id === this.layout?.focused);
    return pane?.tabs.find((t) => t.id === pane.active);
  }

  /** 境目を動かしている間は画面だけを変え、放したら保存する。 */
  drag(split: number, ratio: number): void {
    if (this.layout) this.layout = { ...this.layout, root: resized(this.layout.root, split, ratio) };
  }
  drop = (split: number, ratio: number) => this.#change((port, task) => port.resizeSplit(task, split, ratio));

  #change(act: (port: LayoutPort, task: number) => Promise<Layout>): Promise<void> {
    const done = this.#turn.then(async () => {
      try {
        this.layout = await act(this.#port, this.#task);
        this.#settle();
      } catch (e) {
        this.#fail(toMessage(e));
      }
    });
    this.#turn = done;
    return done;
  }
}
