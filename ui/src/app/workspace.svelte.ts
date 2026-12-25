import { tick } from 'svelte';
import { message, type Message } from '../domain/translate.ts';
import type { Board, Branch, Making, Place, Plan, Port, Project, TaskChange } from '../domain/workspace.ts';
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
  /** 開いたタスク。新しく開いた順 */
  // shortcut: アプリを開き直すと、最後に開いたものだけになる。前の順が要るようになったら、一覧と一緒に保存する
  recent: number[] = [];
  /** toTerminal を呼んだ回数 */
  called = $state(0);
  /** 画面の下に出す失敗（一覧の読み込み、プロジェクトの追加と並べ替え、タブの操作） */
  error = $state.raw<Message | null>(null);
  /** 新しいタスクの画面で、初めに選んでおくプロジェクト。開いていなければ null */
  creating = $state.raw<Project | null>(null);
  /** 新しいタスクの画面で、書きかけのもの。閉じても、次に開くまで残す */
  draft = $state({ title: '', prompt: '' });
  /** 足したばかりのプロジェクトか、タスク。サイドバーが、折りたたみや検索で隠れていれば見せる */
  added = $state.raw<{ project: number; task?: number } | null>(null);
  /** 一覧に出す画像の URL（プロジェクトの番号 → URL）。無いか、まだ読んでいなければ、頭文字を出す */
  images = $state.raw<Record<number, string | null>>({});
  /** 最後に頼んだ画像 */
  readonly #asked = new Map<number, Promise<string | null>>();
  readonly #port: WorkspacePort;
  /** 一覧が変わらないことを、直に頼む口（今ある worktree を調べるなど） */
  readonly port: Pick<WorkspacePort, 'madeWorktree' | 'worktrees' | 'folderSize' | 'removeWorktree' | 'stopMoving'>;
  /** ピン留めや片付けと、それを元に戻すこと */
  readonly tidy: Tidy;
  readonly view: SidebarView;

  constructor(port: WorkspacePort) {
    this.#port = this.port = port;
    this.tidy = new Tidy(port, this);
    this.view = new SidebarView(port);
  }

  /** 開いているタスク。開くと、次に起動したときのために覚える。 */
  get task(): number | null {
    return this.#task;
  }
  set task(task: number | null) {
    if (this.#task !== null && task !== this.#task) {
      this.#past = [...this.#past.slice(-49), this.#task];
      this.#future = [];
    }
    this.#open(task);
  }

  /** 前に開いていたタスクと、戻ったので次に進めるタスク。新しいものほど後ろ */
  #past: number[] = [];
  #future: number[] = [];
  /** 前に開いていたタスクに戻る（by が 1 なら、進む）。もう無いものは飛ばす。移ったら true。 */
  travel(by: 1 | -1): boolean {
    const here = (id: number) => id !== this.#task && this.board.tasks.some((task) => task.id === id);
    const [from, to] = by < 0 ? [this.#past, this.#future] : [this.#future, this.#past];
    const at = from.findLastIndex(here);
    if (at < 0) return false;
    const next = from[at];
    from.length = at;
    if (this.#task !== null) to.push(this.#task);
    this.#open(next);
    return true;
  }

  #open(task: number | null): void {
    this.#task = task;
    if (task === null) return;
    this.recent = [task, ...this.recent.filter((id) => id !== task)];
    // 開くと、未読でなくなる（core でも消える）
    if (this.board.tasks.some(({ id, unread }) => id === task && unread)) this.board = { ...this.board, tasks: this.board.tasks.map((one) => (one.id === task ? { ...one, unread: false } : one)) };
    // 覚えられなくても、次に開いたときに選び直すだけなので、知らせない
    void this.#port.openTask(task).catch(() => {});
  }

  /** 開いているタスクがまだ使えなければ、その様子。 */
  get making(): Making | null {
    return this.board.tasks.find((t) => t.id === this.task)?.making ?? null;
  }

  /** 選んでいるプロジェクト。タスクを開いていれば、それが入っているもの。選ぶと、タスクは閉じる（ターミナルは動き続ける）。 */
  get project(): number | null {
    return this.board.tasks.find((t) => t.id === this.task)?.project ?? this.#picked;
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

  /** フォルダを選び直してもらう。 */
  async relocateProject(project: number): Promise<void> {
    const board = await this.#port.relocateProject(project);
    if (board) this.board = board;
  }

  /** プロジェクトのフォルダで作業しているタスクを、worktree に移す。できるまで待つ。 */
  async moveOut(task: number, place: Place): Promise<void> {
    await this.#port.moveOut(task, place);
    await this.reload();
  }

  /** プロジェクトを選ばずに始めたタスクのフォルダを、プロジェクトにする。 */
  async promoteTask(task: number): Promise<void> {
    this.board = await this.#port.promoteTask(task);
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

  /** worktree の起点に選べるブランチ。打ち込んでも選べるので、読めなくても知らせない。 */
  async branches(project: number): Promise<Branch[]> {
    return this.#port.branches(project).catch(() => []);
  }

  /** タスクを一覧に足し、番号を返す。worktree などは、裏で用意される（Task.making）。project が null なら、プロジェクトを選ばずに始める。失敗したら Message で reject する。 */
  async addTask(project: number | null, title: string, plan: Plan): Promise<number> {
    const task = await (project === null ? this.#port.addScratchTask(title, plan.launch) : this.#port.addTask(project, title, plan));
    // 並べるプロジェクトは、初めて使ったときにできる
    if (project === null) await this.reload();
    // 返事は、裏で進み始める前のもの。止まっているように見せない
    if (task.making) task.making.step ??= plan.place.kind === 'project' ? 'start' : 'fetch';
    // 裏で進んだことが、返事より先に届いて、一覧を読み直していることがある
    if (!this.board.tasks.some(({ id }) => id === task.id)) this.board = { ...this.board, tasks: [...this.board.tasks, task] };
    // 渡していない指示（渡せないエージェントを選んだなど）は、次のために残す
    this.draft = { title: '', prompt: plan.launch?.prompt ? '' : this.draft.prompt };
    this.added = { project: task.project, task: task.id };
    return task.id;
  }

  /** 用意の途中で止まったタスクの続きを始める。skip なら、止まった所を飛ばす。 */
  async resumeTask(task: number, skip: boolean): Promise<void> {
    try {
      await this.#port.resumeTask(task, skip);
    } catch (e) {
      this.error = toMessage(e);
    }
  }

  /** 裏で worktree ができた。 */
  made(stale: boolean, incomplete: boolean): void {
    if (stale) this.error = message('task-worktree-stale');
    if (incomplete) this.error = message('task-worktree-incomplete');
  }

  /** 失敗したら Message で reject する。下のものも同じ。 */
  async renameTask(task: number, title: string): Promise<void> {
    this.board = await this.#port.renameTask(task, title);
  }

  /** 元に戻すまでもない変更（未読・通知・メモ）。元に戻せるものは tidy。 */
  async changeTasks(tasks: number[], change: TaskChange): Promise<void> {
    this.board = await this.#port.changeTasks(tasks, change);
  }

  /** それぞれのタスクの作業フォルダで、今選んでいるブランチ。 */
  taskBranches = () => this.#port.taskBranches();
  /** 中で動いているものが待ち受けているポート。 */
  ports = () => this.#port.ports();
  stopPort = ({ pid, port }: Port) => this.#port.stopPort(pid, port);

  /** グループに入れる。空なら、外す。 */
  async groupProjects(projects: Project[], group: string): Promise<void> {
    for (const { id } of projects) this.board = await this.#port.groupProject(id, group);
  }

  /** 中のターミナルを全部止める。開いているタスクなら、先に閉じる（出したまま止めると、終わったシェルのタブが閉じる）。 */
  async stopTasks(tasks: number[]): Promise<void> {
    if (this.task !== null && tasks.includes(this.task)) {
      this.project = this.project;
      await tick();
    }
    await this.#port.stopTasks(tasks);
  }

  /** save なら、失うものを、git の stash などに移してから消す。 */
  async removeTask(task: number, keep: boolean, save = false): Promise<void> {
    await this.#port.removeTask(task, keep, save);
    // 下のタスクは、1 つ上に付く（core も同じ）
    const parent = this.board.tasks.find((t) => t.id === task)?.parent ?? null;
    this.#keep({ ...this.board, tasks: this.board.tasks.filter((t) => t.id !== task).map((t) => (t.parent === task ? { ...t, parent } : t)) });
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
    if (!board.tasks.some((t) => t.id === this.task)) this.project = board.projects.some((p) => p.id === project) ? project : null;
  }
}
