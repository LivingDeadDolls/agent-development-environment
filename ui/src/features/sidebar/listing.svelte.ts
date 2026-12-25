import { tick } from 'svelte';
import type { Settings } from '../../app/settings.svelte.ts';
import { statesOf } from '../../app/state-label.ts';
import type { Workspace } from '../../app/workspace.svelte.ts';
import { ARCHIVED, childrenKey, groupKey, PINNED, sectionsOf, shifted, SNOOZED, stateOf, type Section } from '../../domain/sections.ts';
import type { Project, Task } from '../../domain/workspace.ts';
import type { Live } from './live.svelte.ts';

/** 一覧に今出ているもの（検索・絞り込み・折りたたみをかけた段と行）と、その間の移動。 */
export class Listing {
  query = $state('');
  /** キーボードのある行 */
  focused = $state<number | null>(null);
  /** 並べる元。乗せている間は変えない（押そうとした行が、動かないように） */
  #held = $state.raw<ReadonlyMap<number, { recent: number; urgency: number }> | null>(null);
  readonly #workspace: Workspace;
  readonly #settings: Settings;
  readonly #live: Live;
  readonly #list: () => HTMLElement;

  constructor(workspace: Workspace, settings: Settings, live: Live, list: () => HTMLElement) {
    this.#workspace = workspace;
    this.#settings = settings;
    this.#live = live;
    this.#list = list;
  }

  readonly searching = $derived.by(() => this.query.trim() !== '');
  readonly sections = $derived.by((): Section[] =>
    sectionsOf(this.#workspace.board, {
      query: this.query,
      view: this.#workspace.view.now,
      states: statesOf(this.#settings.config.tasks.states),
      isOpen: ({ id }) => id === this.#workspace.task,
      urgency: (task) => this.#held?.get(task.id)?.urgency ?? this.#live.urgency(task),
      // 乗せている間に呼ばれたものも、すぐに出す
      waiting: (task) => Math.min(this.#live.urgency(task), this.#held?.get(task.id)?.urgency ?? Infinity) <= 2,
      recent: (task) => this.#held?.get(task.id)?.recent ?? task.active,
      running: this.#live.isRunning,
    }),
  );
  /** 見えている行。上からの順 */
  readonly shown = $derived.by((): Task[] => this.sections.flatMap(({ open, rows }) => (open ? rows.map(({ task }) => task) : [])));
  /** Tab で止まる行 */
  readonly stop = $derived.by((): number | undefined => [this.focused, this.#workspace.task].find((id) => this.shown.some((task) => task.id === id)) ?? this.shown[0]?.id);

  hold = (): void => {
    this.#held ??= new Map(this.#workspace.board.tasks.map((task) => [task.id, { recent: task.active, urgency: this.#live.urgency(task) }]));
  };
  release = (): void => {
    this.#held = null;
  };

  /** タスクの出ている段。グループをたたんでいれば、その見出し */
  sectionOf = (task: number): Section | undefined => this.sections.find(({ heading, open, tasks }) => !(heading && open) && tasks.some(({ id }) => id === task));

  fold(key: string, folded: boolean): void {
    const { view } = this.#workspace;
    view.change({ folds: { ...view.now.folds, [key]: folded } });
  }

  /** プロジェクトの段（状態でまとめていれば、その段）を、全部たたむか広げる。グループは、広げるときだけ（たたむと、中の見出しまで消える） */
  foldAll(folded: boolean): void {
    const { view, board } = this.#workspace;
    const groups = folded ? [] : board.projects.flatMap(({ group }) => (group ? groupKey(group) : []));
    const others = this.sections.flatMap(({ key, heading }) => (heading || [PINNED, SNOOZED, ARCHIVED].includes(key) ? [] : key));
    const keys = [...groups, ...others, ...board.projects.map(({ id }) => `${id}`)];
    view.change({ folds: { ...view.now.folds, ...Object.fromEntries(keys.map((key) => [key, folded])) } });
  }
  /** 1 つでも広げてあれば、全部たたむ。 */
  toggleAll(): void {
    this.foldAll(this.sections.some(({ key, project, open }) => open && (project || stateOf(key) !== null)));
  }

  /** 中にあるものを広げて、行を見える所に出す。 */
  async show(task: Task): Promise<void> {
    // グループと、その中の段
    for (let i = 0; i < 2; i++) {
      const section = this.sectionOf(task.id);
      if (section && !section.open) this.fold(section.key, false);
    }
    const { view, board } = this.#workspace;
    for (let { parent } = task; parent !== null; parent = board.tasks.find(({ id }) => id === parent)?.parent ?? null) {
      if (view.now.folds[childrenKey(parent)]) this.fold(childrenKey(parent), false);
    }
    await tick();
    this.#list().querySelector(`[data-task="${task.id}"]`)?.scrollIntoView({ block: 'nearest' });
  }
  /** 隠れているわけ（サイドバー・検索・絞り込み）を外して、行を出す。stay なら、サイドバーは隠したままにする。 */
  async reveal(task: Task, stay = false): Promise<void> {
    const { view } = this.#workspace;
    if (view.now.hidden && !stay) view.change({ hidden: false });
    if (!this.sectionOf(task.id)) this.query = '';
    if (!this.sectionOf(task.id)) view.change({ filters: [], hiddenProjects: view.now.hiddenProjects.filter((id) => id !== task.project) });
    await this.show(task);
  }

  /** 隠れているわけを外して、プロジェクトを出す。 */
  revealProject(project: number): void {
    const { view, board } = this.#workspace;
    this.query = '';
    const group = board.projects.find(({ id }) => id === project)?.group;
    const folds = { ...view.now.folds, [project]: false, ...(group && { [groupKey(group)]: false }) };
    view.change({ folds, hiddenProjects: view.now.hiddenProjects.filter((id) => id !== project) });
  }

  focusRow(task: number): void {
    this.#list().querySelector<HTMLElement>(`[data-task="${task}"] button`)?.focus();
  }

  /** 並んでいる順で、開いているタスクの隣（片付けたものは飛ばす）。端の次は、反対の端 */
  beside(by: 1 | -1): Task | undefined {
    const all = this.sections.flatMap(({ key, heading, open, rows, tasks }) => (key === ARCHIVED || (heading && open) ? [] : open ? rows.map(({ task }) => task) : tasks));
    const at = all.findIndex(({ id }) => id === this.#workspace.task);
    return all.at(at < 0 ? (by > 0 ? 0 : -1) : (at + by) % all.length);
  }

  /** 開いているタスクを一覧から除いたら、続けて次のものを見られるように、すぐ下（無ければ上）のものを開く。 */
  nextTo(tasks: Task[]): number | null {
    const listed = this.shown.filter(({ archived, snoozed }) => archived === null && snoozed === null);
    const at = listed.findIndex(({ id }) => id === this.#workspace.task);
    const left = (task: Task) => !tasks.some(({ id }) => id === task.id);
    return at < 0 ? null : ((listed.slice(at).find(left) ?? listed.slice(0, at).findLast(left))?.id ?? null);
  }

  /** 同じ段の中で、1 つ上か下に動かす。手で並べているときだけ。 */
  async shift(task: Task, by: 1 | -1): Promise<void> {
    const { view, board, tidy } = this.#workspace;
    const section = this.sectionOf(task.id);
    const before = section && !this.searching && view.now.sort === 'manual' ? shifted(section, task.id, by, board.tasks) : undefined;
    if (before === undefined) return;
    const focused = this.#list().contains(document.activeElement);
    await tidy.move([task.id], before);
    await this.show(task);
    if (focused) this.focusRow(task.id);
  }

  /** プロジェクトを、見えている並びの index 番目（自分を除いて数える）に動かす。グループの中と外は、またがない（入れる・外すのは、メニューから）。 */
  moveProject(project: number, index: number): void {
    const { board } = this.#workspace;
    const own = board.projects.find(({ id }) => id === project);
    const order = this.sections.flatMap(({ project: one }) => (one && one.id !== project ? one : []));
    const [above, below]: (Project | undefined)[] = [order[index - 1], order[index]];
    const fits = own?.group ? [above, below].some((one) => one?.group === own.group) : !above?.group || above.group !== below?.group;
    if (!fits) return;
    const others = board.projects.filter(({ id }) => id !== project);
    // グループの中では、上のもののすぐ後ろ（下のものは、グループの外のことがある）
    const at = own?.group && above?.group === own.group ? others.indexOf(above) + 1 : below ? others.indexOf(below) : others.length;
    void this.#workspace.moveProject(project, at);
  }
}
