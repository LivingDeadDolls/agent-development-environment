import { plain } from './plain.ts';
import type { Board, Project, Task, View } from './workspace.ts';

/** 段の中の行。入れ子のタスクは、親のすぐ下に来る。 */
export interface Row {
  task: Task;
  /** この段にいる親。いなければ null */
  parent: number | null;
  /** 何段下か */
  depth: number;
  /** この段にいる、すぐ下のタスクの数 */
  children: number;
  /** 下のタスクを、たたんでいる */
  folded: boolean;
  /** たたんでいるので出ていない、下のタスクの全部 */
  hidden: number[];
}

/** サイドバーの段 1 つ。 */
export interface Section {
  /** 段の名前（たたんでいるかを覚えるのに使う）。プロジェクトの段はその番号、状態の段は `state:<状態>`、グループの見出しは `group:<名前>` */
  key: string;
  /** プロジェクトの段なら、それ */
  project: Project | null;
  /** たたんだものも入れた、この段の全部（グループの見出しなら、中のプロジェクトの全部） */
  tasks: Task[];
  rows: Row[];
  /** グループの中の段 */
  grouped: boolean;
  /** 自分では行を持たない、グループの見出し */
  heading: boolean;
  open: boolean;
}
export const PINNED = 'pinned';
export const SNOOZED = 'snoozed';
export const ARCHIVED = 'archived';
/** まとめないときの、1 つだけの段 */
export const ALL = 'all';
const stateKey = (state: string) => `state:${state}`;
/** 状態の段なら、その状態（付けていないものの段なら空）。ほかの段なら null */
export const stateOf = (key: string): string | null => (key.startsWith('state:') ? key.slice('state:'.length) : null);
export const groupKey = (group: string) => `group:${group}`;
/** グループの見出しなら、その名前。ほかの段なら null */
export const groupOf = (key: string): string | null => (key.startsWith('group:') ? key.slice('group:'.length) : null);
/** 入れ子の親をたたんでいるかを覚える名前 */
export const childrenKey = (task: number) => `task:${task}`;

/** 並べるのに要る、タスクのほかのこと */
export interface Facts {
  query: string;
  view: View;
  /** 選べる状態の名前 */
  states: readonly string[];
  /** 開いているタスクか。絞り込みに合わなくても出す（未読のものを押したとたんに、消えないように） */
  isOpen: (task: Task) => boolean;
  /** 確認の要る順。小さいほど先 */
  urgency: (task: Task) => number;
  /** 利用者を待っている（未読・確認待ち・エラー） */
  waiting: (task: Task) => boolean;
  /** 最後に動いた時刻 */
  recent: (task: Task) => number;
  /** 中で何かが動いている */
  running: (task: Task) => boolean;
}

const names = new Intl.Collator(undefined, { numeric: true });

/** 絞り込みに合うか */
function passes(task: Task, { view: { filters }, waiting, running, isOpen }: Facts): boolean {
  // かけていないときは、開いているものを聞かない（聞くと、開くたびに、一覧の全部を描き直す）
  if (!filters.length) return true;
  return filters.every((filter) => ({ attention: waiting(task), running: running(task), worktree: task.folder !== null, mine: !task.by_cli })[filter]) || isOpen(task);
}

/** 並べ方に合わせる。手で並べた順なら、そのまま。 */
function sorted(tasks: Task[], { view: { sort }, urgency, recent }: Facts): Task[] {
  if (sort === 'manual') return tasks;
  const newer = (a: Task, b: Task) => recent(b) - recent(a);
  return tasks.toSorted({ name: (a: Task, b: Task) => names.compare(a.title, b.title), recent: newer, attention: (a: Task, b: Task) => urgency(a) - urgency(b) || newer(a, b) }[sort]);
}

/** 親がこの段にいるものを、その下に入れる。 */
function nested(tasks: Task[], folds: View['folds']): Row[] {
  const here = new Set(tasks.map(({ id }) => id));
  const under = new Map<number | null, Task[]>();
  for (const task of tasks) {
    const parent = task.parent !== null && here.has(task.parent) ? task.parent : null;
    under.set(parent, [...(under.get(parent) ?? []), task]);
  }
  const rows = (parent: number | null, depth: number): Row[] =>
    (under.get(parent) ?? []).flatMap((task) => {
      const children = under.get(task.id)?.length ?? 0;
      const folded = children > 0 && !!folds[childrenKey(task.id)];
      const below = rows(task.id, depth + 1);
      const hidden = folded ? below.flatMap((row) => [row.task.id, ...row.hidden]) : [];
      return [{ task, parent, depth, children, folded, hidden }, ...(folded ? [] : below)];
    });
  return rows(null, 0);
}

/**
 * 上から、ピン留め・まとめ方に合わせた段・スヌーズ中（早く戻る順。時刻の無いものは最後）・片付け済み（新しく片付けた順）。
 * タスクは、どれか 1 つの段にだけ出る。query があれば、名前が一致したプロジェクトのタスクは全部、ほかは一致したタスクだけを残し、
 * 絞り込みは効かせない。何も残らない段は出さない。
 */
export function sectionsOf({ projects, tasks }: Board, facts: Facts): Section[] {
  const { view, states } = facts;
  const word = plain(facts.query.trim());
  const hit = (text: string) => plain(text).includes(word);
  const named = new Set(projects.filter(({ name }) => hit(name)).map(({ id }) => id));
  const visible = projects.filter(({ id }) => word || !view.hiddenProjects.includes(id));
  const ids = new Set(visible.map(({ id }) => id));
  const found = tasks.filter((task) => ids.has(task.project) && (named.has(task.project) || hit(task.title) || hit(task.note)));
  const placed = found.filter((task) => task.archived === null && task.snoozed === null);
  const listed = sorted(word ? placed : placed.filter((task) => passes(task, facts)), facts);
  const snoozed = found.filter((task) => task.archived === null && task.snoozed !== null).toSorted((a, b) => (a.snoozed || Infinity) - (b.snoozed || Infinity) || 0);
  const archived = found.filter((task) => task.archived !== null).toSorted((a, b) => b.archived! - a.archived!);

  const isOpen = (key: string) => word !== '' || !(view.folds[key] ?? (key === ARCHIVED || key === SNOOZED));
  const make = (key: string, tasks: Task[], more: Partial<Section> = {}): Section => ({ key, project: null, tasks, rows: nested(tasks, word ? {} : view.folds), grouped: false, heading: false, open: isOpen(key), ...more });
  const some = (key: string, tasks: Task[]): Section[] => (tasks.length ? [make(key, tasks)] : []);
  const flat = (key: string, tasks: Task[]): Section[] => some(key, tasks).map((section) => ({ ...section, rows: tasks.map((task) => ({ task, parent: null, depth: 0, children: 0, folded: false, hidden: [] })) }));

  const loose = listed.filter((task) => !task.pinned);
  const middle = (): Section[] => {
    if (view.group === 'none') return some(ALL, loose);
    if (view.group === 'state') {
      // 設定から消した名前が付いたものも、その名前のまま出す
      const others = [...new Set(loose.map(({ state }) => state))].filter((state) => state && !states.includes(state));
      return [...states, ...others, ''].flatMap((state) => some(stateKey(state), loose.filter((task) => task.state === state)));
    }
    const latest = (project: Project) => Math.max(0, ...tasks.filter((task) => task.project === project.id).map(facts.recent));
    const order = view.projectSort === 'recent' ? visible.toSorted((a, b) => latest(b) - latest(a)) : visible;
    const own = order.map((project) => make(`${project.id}`, loose.filter((task) => task.project === project.id), { project, grouped: project.group !== '' })).filter(({ project, tasks }) => named.has(project!.id) || tasks.length > 0);
    // 同じグループのものは、1 つ目のものの所に集める
    return own.flatMap((section, i) => {
      const { group } = section.project!;
      if (!group) return [section];
      const inside = own.filter(({ project }) => project!.group === group);
      if (own.indexOf(inside[0]) !== i) return [];
      const heading = make(groupKey(group), inside.flatMap(({ tasks }) => tasks), { heading: true, rows: [] });
      return [heading, ...(heading.open ? inside : [])];
    });
  };
  return [...some(PINNED, listed.filter((task) => task.pinned)), ...middle(), ...flat(SNOOZED, snoozed), ...flat(ARCHIVED, archived)];
}

/** ドラッグしたタスクを放すと、どの段の、どのタスクの前に入るか。before が null なら、並びの最後。 */
export interface Landing {
  section: string;
  before: number | null;
  /** 新しい親（null なら、親から出る）。変わらなければ、無い */
  parent?: number | null;
}

/** そのタスクを入れられる段か。プロジェクトの段には、そのプロジェクトのタスクだけが入る。 */
const accepts = ({ key }: Section, task: Task) => [PINNED, ARCHIVED, ALL, `${task.project}`].includes(key) || stateOf(key) !== null;

/**
 * spots は、見えているものを上から並べたもの（動かしているタスクは除く）。タスクはその番号、段の見出しは `spotOf` の番号。index は、その中の、入れる所。
 * 分けたタスクの間に入れると、同じ親の下に入り、外に出すと、親から出る（親の並びのすぐ下までは、その一番下とみなす）。
 * 入れられない所なら null。manual は、手で並べているか（そうでなければ、ほかの段へ移せるだけ）。
 */
export function landing(task: Task, spots: number[], index: number, all: Task[], sections: Section[], manual = true): Landing | null {
  // 一番上の見出しより上は、その段の初めとみなす
  const at = Math.max(index, 1);
  const head = spots.slice(0, at).findLast((spot) => spot < 0);
  const section = sections[-(head ?? 0) - 1];
  if (!section || !accepts(section, task)) return null;
  const before = spots[at] > 0 ? spots[at] : nextAt(section, task.id, Infinity, all);
  const inside = section.tasks.some(({ id }) => id === task.id);
  if (!manual) return inside ? null : { section: section.key, before };
  const parentOf = (id: number | null) => section.rows.find((row) => row.task.id === id)?.parent ?? null;
  const isUnder = (id: number | null, top: number): boolean => id !== null && (id === top || isUnder(parentOf(id), top));
  const [parent, own] = [parentOf(spots[at] ?? null), parentOf(task.id)];
  if (own !== null && isUnder(spots[at - 1], own) && !isUnder(parent, own)) return { section: section.key, before: nextAt({ tasks: beside(section, own) }, task.id, Infinity, all) };
  // 自分の下と、ほかのプロジェクトのタスクの下には、入れられない
  if (isUnder(parent, task.id) || (parent !== null && all.find(({ id }) => id === parent)?.project !== task.project)) return null;
  return { section: section.key, before, ...(parent === own ? {} : { parent }) };
}

/** 段の中の、同じ親のもの。 */
const beside = ({ rows }: Section, parent: number | null): Task[] => rows.filter((row) => row.parent === parent).map(({ task }) => task);

/** 同じ段の中で、1 つ上（by が -1）か下に動かすときの、すぐ次のタスク。動かせなければ undefined。分けたタスクは、同じ親のものの間だけで動く。 */
export function shifted(section: Section, task: number, by: 1 | -1, all: Task[]): number | null | undefined {
  const mine = section.rows.find((row) => row.task.id === task);
  if (!mine || [SNOOZED, ARCHIVED].includes(section.key)) return undefined;
  const tasks = beside(section, mine.parent);
  const to = tasks.indexOf(mine.task) + by;
  return to < 0 || to >= tasks.length ? undefined : nextAt({ tasks }, task, to, all);
}

/** 段の中の index 番目（自分を除いて数える）に入れるときの、すぐ次のタスク。全部の並びの最後なら null。 */
export function nextAt(section: Pick<Section, 'tasks'>, task: number, index: number, all: Task[]): number | null {
  const others = section.tasks.filter(({ id }) => id !== task);
  if (others[index]) return others[index].id;
  // 段の最後のもののすぐ次
  const rest = all.filter(({ id }) => id !== task);
  const last = rest.findIndex(({ id }) => id === others.at(-1)?.id);
  return last < 0 ? null : (rest[last + 1]?.id ?? null);
}

/** 段の見出しの、spots での番号（タスクの番号と重ならない）。index は、段の並びでの番号 */
export const spotOf = (index: number) => -index - 1;
