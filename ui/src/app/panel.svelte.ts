import type { Panel } from '../domain/layout.ts';
import type { LayoutPort } from '../ports/layout.ts';

/** 右のサイドパネル。どのタスクでも同じ。開いているか・幅・中身は、次に起動したときのために覚える。 */
export class SidePanel {
  #now = $state.raw<Panel>({ open: false, width: 300, view: '', data: {} });
  /** キーボードの相手か。中身は、なったら自分で受け取りに行く。受け取らなければ、枠（features/panel/SidePanel.svelte）が受け取る */
  focused = $state(false);
  readonly #port: LayoutPort;
  /** パネル全体を書き換えるので、前の保存が終わってから、次に書く中身を決める */
  #turn: Promise<void> = Promise.resolve();

  constructor(port: LayoutPort) {
    this.#port = port;
  }

  get open(): boolean {
    return this.#now.open;
  }
  get width(): number {
    return this.#now.width;
  }
  get view(): string {
    return this.#now.view;
  }

  /** その中身が覚えておいたもの。無ければ null */
  data = (view: string): unknown => this.#now.data[view] ?? null;

  /** 覚えてあるものにする。読めなければ、今のまま（一覧を読めないことは、別に知らせている）。 */
  async load(): Promise<void> {
    const turn = this.#turn;
    await turn;
    const panel = await this.#port.panel().catch(() => this.#now);
    if (turn !== this.#turn) return;
    this.#now = panel;
    if (!this.open) this.focused = false;
  }

  toggle(): void {
    this.#change({ open: !this.open });
  }

  /** 中身を選んで開く。 */
  show(view: string): void {
    this.#change({ open: true, view });
  }

  /** 中身を選んで開き、キーボードを向ける。 */
  enter(view: string): void {
    this.show(view);
    this.focused = true;
  }

  /** 中身が、次に出したときのために覚えておく。失敗したら、その中身に知らせる。 */
  keep(view: string, data: unknown): Promise<void> {
    return this.#save({ view, data });
  }

  /** 幅を変える。つかんで動かしている間は、keep を false にして、画面だけを変える。 */
  resize(width: number, keep: boolean): void {
    if (keep) this.#change({ width });
    else this.#now = { ...this.#now, width };
  }

  #change(change: Partial<Omit<Panel, 'data'>>): void {
    this.#now = { ...this.#now, ...change };
    if (!this.open) this.focused = false;
    // 開閉や幅は、覚えられなくても、次に開いたときに直すだけなので、知らせない
    void this.#save();
  }

  #save(item?: { view: string; data: unknown }): Promise<void> {
    const panel = this.#now;
    const done = this.#turn.then(async () => {
      const data = item ? { ...this.#now.data, [item.view]: item.data } : this.#now.data;
      await this.#port.setPanel({ ...panel, data });
      // 失敗した値を次の保存に混ぜない。待つ間に変わった開閉や幅も戻さない
      if (item) this.#now = { ...this.#now, data };
    });
    // 失敗しても次の番は進める。keep には、成否をそのまま返す
    this.#turn = done.catch(() => {});
    return done;
  }
}
