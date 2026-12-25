import type { Panel } from '../domain/layout.ts';
import type { LayoutPort } from '../ports/layout.ts';

/** 右のサイドパネル。どのタスクでも同じ。開いているか・幅・中身は、次に起動したときのために覚える。 */
export class SidePanel {
  #now = $state.raw<Panel>({ open: false, width: 300, view: '', order: [], hidden: [], data: {} });
  /** キーボードの相手か。中身は、なったら自分で受け取りに行く。受け取らなければ、枠（features/panel/SidePanel.svelte）が受け取る */
  focused = $state(false);
  readonly #port: LayoutPort;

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

  get order(): string[] {
    return this.#now.order;
  }
  get hidden(): string[] {
    return this.#now.hidden;
  }

  /** 上のタブの順と、出さないものを変える。 */
  arrange(change: Partial<Pick<Panel, 'order' | 'hidden'>>): void {
    void this.#change(change);
  }

  /** その中身が覚えておいたもの。無ければ null */
  data = (view: string): unknown => this.#now.data[view] ?? null;

  /** 覚えてあるものにする。読めなければ、今のまま（一覧を読めないことは、別に知らせている）。 */
  async load(): Promise<void> {
    this.#now = await this.#port.panel().catch(() => this.#now);
    if (!this.open) this.focused = false;
  }

  toggle(): void {
    void this.#change({ open: !this.open });
  }

  /** 中身を選んで開く。 */
  show(view: string): void {
    void this.#change({ open: true, view });
  }

  /** 中身を選んで開き、キーボードを向ける。 */
  enter(view: string): void {
    this.show(view);
    this.focused = true;
  }

  /** 中身が、次に出したときのために覚えておく。 */
  keep(view: string, data: unknown): Promise<void> {
    return this.#change({ data: { ...this.#now.data, [view]: data } });
  }

  /** 幅を変える。つかんで動かしている間は、keep を false にして、画面だけを変える。 */
  resize(width: number, keep: boolean): void {
    if (keep) void this.#change({ width });
    else this.#now = { ...this.#now, width };
  }

  async #change(change: Partial<Panel>): Promise<void> {
    this.#now = { ...this.#now, ...change };
    if (!this.open) this.focused = false;
    // 覚えられなくても、次に開いたときに直すだけなので、知らせない
    await this.#port.setPanel(this.#now).catch(() => {});
  }
}
