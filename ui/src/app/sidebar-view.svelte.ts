import { FIRST_VIEW, type View } from '../domain/workspace.ts';
import type { WorkspacePort } from '../ports/workspace.ts';

/** サイドバーの見せ方。変えると、次に起動したときのために覚える。 */
export class SidebarView {
  now = $state.raw<View>(FIRST_VIEW);
  readonly #port: Pick<WorkspacePort, 'view' | 'saveView'>;

  constructor(port: Pick<WorkspacePort, 'view' | 'saveView'>) {
    this.#port = port;
  }

  /** 読めなければ、初めの形のまま（一覧を読めないことは、別に知らせている）。 */
  async load(): Promise<void> {
    this.now = { ...FIRST_VIEW, ...(await this.#port.view().catch(() => null)) };
  }

  /** つかんで動かしている間は、keep を false にして、画面だけを変える。 */
  change(change: Partial<View>, keep = true): void {
    this.now = { ...this.now, ...change };
    // 覚えられなくても、次に開いたときに直すだけなので、知らせない
    if (keep) void this.#port.saveView(this.now).catch(() => {});
  }
}
