import type { Panel } from '../domain/layout.ts';
import type { LayoutPort } from '../ports/layout.ts';

/** 右のサイドパネル。どのタスクでも同じ。開いているか・幅・中身は、次に起動したときのために覚える。 */
export class SidePanel {
  #now = $state.raw<Panel>({ open: false, width: 300, view: '' });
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

  /** 覚えてあるものにする。読めなければ、今のまま（一覧を読めないことは、別に知らせている）。 */
  async load(): Promise<void> {
    this.#now = await this.#port.panel().catch(() => this.#now);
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

  /** 幅を変える。つかんで動かしている間は、keep を false にして、画面だけを変える。 */
  resize(width: number, keep: boolean): void {
    if (keep) this.#change({ width });
    else this.#now = { ...this.#now, width };
  }

  #change(change: Partial<Panel>): void {
    this.#now = { ...this.#now, ...change };
    if (!this.open) this.focused = false;
    // 覚えられなくても、次に開いたときに直すだけなので、知らせない
    void this.#port.setPanel(this.#now).catch(() => {});
  }
}
