import { message, type Message } from '../domain/translate.ts';
import type { Board, Cleanup, Project } from '../domain/workspace.ts';
import type { WorkspacePort } from '../ports/workspace.ts';
import { SidebarView } from './sidebar-view.svelte.ts';
import { Tidy } from './tidy.svelte.ts';
import { toMessage } from './to-message.ts';

/** 一覧と、選んでいるもの。 */
export class Workspace {
  board = $state.raw<Board>({ projects: [], tasks: [], opened: null });
  #task = $state<number | null>(null);
  /** タスクを開かずに選んだプロジェクト */
  #picked = $state<number | null>(null);
  // 一覧の各行から読むので、タスクの所属先は一度だけ探す
  #project = $derived.by(() => {
    const task = this.#task;
    if (task === null) return this.#picked;
    return this.board.tasks.find((t) => t.id === task)?.project ?? this.#picked;
  });
  /** 開いたタスク。新しく開いた順 */
  // shortcut: アプリを開き直すと、最後に開いたものだけになる。前の順が要るようになったら、一覧と一緒に保存する
  recent: number[] = [];
  /** toTerminal を呼んだ回数 */
  called = $state(0);
  /** 画面の下に出す失敗（一覧の読み込み、プロジェクトの追加と並べ替え、タブの操作） */
  error = $state.raw<(Message & { also?: Message }) | null>(null);
  /** プロジェクトを追加している（フォルダの選択を 2 つ開かないため） */
  adding = $state(false);
  /** 一覧に出す画像の URL（プロジェクトの番号 → URL）。無いか、まだ読んでいなければ、頭文字を出す */
  images = $state.raw<Record<number, string | null>>({});
  /** 最後に頼んだ画像 */
  readonly #asked = new Map<number, Promise<string | null>>();
  /** タブを離れたときに、下から何行さかのぼって読んでいたか（タスク → ペイン → 位置） */
  readonly #positions = new Map<number, Map<number, { reading: number }>>();
  readonly #port: WorkspacePort;
  /** ピン留めや片付けと、それを元に戻すこと */
  readonly tidy: Tidy;
  readonly view: SidebarView;

  constructor(port: WorkspacePort) {
    this.#port = port;
    this.tidy = new Tidy(port, this);
    this.view = new SidebarView(port);
  }

  /** 開いているタスク。開くと、次に起動したときのために覚える。 */
  get task(): number | null {
    return this.#task;
  }
  set task(task: number | null) {
    this.#task = task;
    if (task === null) return;
    this.recent = [task, ...this.recent.filter((id) => id !== task)];
    // 覚えられなくても、次に開いたときに選び直すだけなので、知らせない
    void this.#port.openTask(task).catch(() => {});
  }

  /** 選んでいるプロジェクト。タスクを開いていれば、それが入っているもの。選ぶと、タスクは閉じる（ターミナルは動き続ける）。 */
  get project(): number | null {
    return this.#project;
  }
  set project(project: number | null) {
    this.task = null;
    this.#picked = project;
  }

  /** 利用者が、ターミナルを使うと決めた。打っている途中の入力欄（検索欄など）からも、キーボードを移す。 */
  toTerminal(): void {
    (document.activeElement as HTMLElement | null)?.blur();
    this.called++;
  }

  /** 画面を片付けるときには、既にペインを消した後かもしれない。位置だけを書き換え、一覧には足し直さない。 */
  terminalPosition(task: number, pane: number): { reading: number } {
    let positions = this.#positions.get(task);
    if (!positions) this.#positions.set(task, (positions = new Map()));
    let position = positions.get(pane);
    if (!position) positions.set(pane, (position = { reading: 0 }));
    return position;
  }

  forgetTerminal(task: number, pane: number): void {
    const positions = this.#positions.get(task);
    if (!positions) return;
    positions.delete(pane);
    if (!positions.size) this.#positions.delete(task);
  }

  /** 一覧を読み、最後に開いていたタスクを開く。 */
  async load(): Promise<void> {
    try {
      [this.board] = await Promise.all([this.#port.board(), this.view.load()]);
      this.#task = this.board.opened;
      this.recent = this.#task === null ? [] : [this.#task];
    } catch (e) {
      this.error = toMessage(e);
    }
  }

  /** ほかで変わった一覧を読み直す。 */
  async reload(): Promise<void> {
    try {
      this.#keep(await this.#port.board());
    } catch (e) {
      this.error = toMessage(e);
    }
  }

  /** タスクを画面に出す。もう出ているか、一覧に無ければ、何もしない。 */
  show(task: number): void {
    if (task !== this.task && this.board.tasks.some((t) => t.id === task)) this.task = task;
  }

  /** 足したもの（もうあるフォルダを選んだときは、その項目）を返す。 */
  async addProject(): Promise<Project | null> {
    this.adding = true;
    this.error = null;
    try {
      const project = await this.#port.addProject();
      if (project && !this.board.projects.some((p) => p.id === project.id)) this.board = { ...this.board, projects: [...this.board.projects, project] };
      return project;
    } catch (e) {
      this.error = toMessage(e);
      return null;
    } finally {
      this.adding = false;
    }
  }

  /** index は、自分を除いた並びでの場所。 */
  async moveProject(project: number, index: number): Promise<void> {
    try {
      this.board = await this.#port.moveProject(project, index);
    } catch (e) {
      this.error = toMessage(e);
    }
  }

  /** 一覧に出す画像を読む。飾りなので、調べられなくても知らせない。 */
  async loadImage(project: number): Promise<void> {
    const asked = this.#port.projectImage(project).catch(() => null);
    this.#asked.set(project, asked);
    const image = await asked;
    // 待つ間に、ほかの画像に変わっていたら、後のほうを出す
    if (this.#asked.get(project) === asked) this.images = { ...this.images, [project]: image };
  }

  /** 表示名を変える。空なら、フォルダの名前に戻す。失敗したら Message で reject する。下の 2 つも同じ。 */
  async renameProject(project: number, name: string): Promise<void> {
    this.board = await this.#port.renameProject(project, name);
  }

  /** 一覧に出す画像を選んでもらう。 */
  async chooseProjectIcon(project: number): Promise<void> {
    const board = await this.#port.chooseProjectIcon(project);
    if (!board) return;
    this.board = board;
    await this.loadImage(project);
  }

  /** 一覧に出す画像を、自動で探すものに戻す。 */
  async resetProjectIcon(project: number): Promise<void> {
    this.board = await this.#port.resetProjectIcon(project);
    await this.loadImage(project);
  }

  /** タスクだけの作業フォルダ（worktree）を作れるプロジェクトか。調べられなければ、作れないものとして扱う。 */
  async canHaveWorktrees(project: number): Promise<boolean> {
    return this.#port.canHaveWorktrees(project).catch(() => false);
  }

  /** タスクを一覧に足し、番号を返す。worktree は、作る worktree のブランチの名前（空なら自動、null なら作らない）。失敗したら Message で reject する。 */
  async addTask(project: number, title: string, worktree: string | null): Promise<number> {
    const { task, stale, incomplete } = await this.#port.addTask(project, title, worktree);
    const copy = incomplete ? message('task-worktree-incomplete') : undefined;
    if (stale) this.error = { ...message('task-worktree-stale'), also: copy };
    else if (copy) this.error = copy;
    // 作ったことで動いたプラグインが、先に一覧を読み直させていることがある
    this.board = { ...this.board, tasks: [...this.board.tasks.filter(({ id }) => id !== task.id), task] };
    return task.id;
  }

  /** 失敗したら Message で reject する。下の 2 つも同じ。 */
  async renameTask(task: number, title: string): Promise<void> {
    const renamed = await this.#port.renameTask(task, title);
    this.board = { ...this.board, tasks: this.board.tasks.map((t) => (t.id === task ? { ...t, title: renamed } : t)) };
  }

  async removeTask(task: number, keep: boolean, cleanup: Cleanup): Promise<void> {
    await this.#port.removeTask(task, keep, cleanup);
    this.#keep({ ...this.board, tasks: this.board.tasks.filter((t) => t.id !== task) });
  }

  async removeProject(project: number): Promise<void> {
    await this.#port.removeProject(project);
    const { projects, tasks } = this.board;
    this.#keep({ ...this.board, projects: projects.filter((p) => p.id !== project), tasks: tasks.filter((t) => t.project !== project) });
  }

  /** 消した後の一覧にする。開いているタスクが消えたら閉じ、プロジェクトは選んだままにする。 */
  #keep(board: Board): void {
    const { project } = this;
    this.board = board;
    const tasks = new Set(board.tasks.map(({ id }) => id));
    for (const id of this.#positions.keys()) if (!tasks.has(id)) this.#positions.delete(id);
    if (this.task === null || !tasks.has(this.task)) this.project = board.projects.some((p) => p.id === project) ? project : null;
  }
}
