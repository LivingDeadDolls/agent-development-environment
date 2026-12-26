import { plain } from './plain.ts';
import type { Board, Project, Task } from './workspace.ts';

/** サイドバーの段 1 つ。 */
export interface Section {
  /** 段の名前（たたんでいるかを覚えるのに使う）。プロジェクトの段は、その番号 */
  key: string;
  /** プロジェクトの段なら、それ */
  project: Project | null;
  tasks: Task[];
  /** スヌーズ中の段なら、その下に並ぶプロジェクトの段 */
  inside?: Section[];
}
export const PINNED = 'pinned';
export const SNOOZED = 'snoozed';
export const ARCHIVED = 'archived';

/** 初めから、たたんである段か */
export const foldedAtFirst = (key: string) => key === ARCHIVED || key === SNOOZED;

/**
 * 上から、ピン留め・プロジェクトごと・スヌーズ中のプロジェクト（asleep は、その番号）・片付け済み（新しく片付けた順）。タスクは、どれか 1 つの段にだけ出る。
 * プロジェクトのフォルダそのもの（Task.home）は、プロジェクトの見出しで開くので、並べない。
 * query があれば、名前が一致したプロジェクトのタスクは全部、ほかは一致したタスクだけを残す。何も残らない段は出さない。
 */
export function sectionsOf({ projects, tasks }: Board, query: string, asleep: ReadonlySet<number> = new Set()): Section[] {
  const word = plain(query.trim());
  const hit = (text: string) => plain(text).includes(word);
  const named = new Set(projects.filter(({ name }) => hit(name)).map(({ id }) => id));
  const found = tasks.filter((task) => !task.home && (named.has(task.project) || hit(task.title)));
  const listed = found.filter((task) => task.archived === null);
  const archived = found.filter((task) => task.archived !== null).toSorted((a, b) => b.archived! - a.archived!);
  const own = (key: string, tasks: Task[]): Section[] => (tasks.length ? [{ key, project: null, tasks }] : []);
  const pinned = listed.filter((task) => task.pinned);
  const inProject = (project: Project): Section => ({ key: `${project.id}`, project, tasks: listed.filter((task) => !task.pinned && task.project === project.id) });
  const shown = projects.map(inProject).filter(({ project, tasks }) => named.has(project!.id) || tasks.length > 0);
  const inside = shown.filter(({ project }) => asleep.has(project!.id));
  return [...own(PINNED, pinned), ...shown.filter((one) => !inside.includes(one)), ...(inside.length ? [{ key: SNOOZED, project: null, tasks: [], inside }] : []), ...own(ARCHIVED, archived)];
}

/** ドラッグしたタスクを放すと、どの段の、どのタスクの前に入るか。before が null なら、並びの最後。 */
export interface Landing {
  section: string;
  before: number | null;
}

/**
 * spots は、見えているものを上から並べたもの（動かしているタスクは除く）。タスクはその番号、段の見出しは `spotOf` の番号。index は、その中の、入れる所。
 * 入れられるのは、ピン留め・片付け済みと、自分のプロジェクトの段だけ。ほかなら null。
 */
export function landing(task: Task, spots: number[], index: number, all: Task[], sections: Section[]): Landing | null {
  // 一番上の見出しより上は、その段の初めとみなす
  const at = Math.max(index, 1);
  const head = spots.slice(0, at).findLast((spot) => spot < 0);
  const section = sections[-(head ?? 0) - 1];
  if (!section || ![PINNED, ARCHIVED, `${task.project}`].includes(section.key)) return null;
  return { section: section.key, before: spots[at] > 0 ? spots[at] : nextAt(section, task.id, Infinity, all) };
}

/** 段の中の index 番目（自分を除いて数える）に入れるときの、すぐ次のタスク。全部の並びの最後なら null。 */
export function nextAt(section: Section, task: number, index: number, all: Task[]): number | null {
  const others = section.tasks.filter(({ id }) => id !== task);
  if (others[index]) return others[index].id;
  // 段の最後のもののすぐ次
  const rest = all.filter(({ id }) => id !== task);
  const last = rest.findIndex(({ id }) => id === others.at(-1)?.id);
  return last < 0 ? null : (rest[last + 1]?.id ?? null);
}

/** 段の見出しの、spots での番号（タスクの番号と重ならない）。index は、段の並びでの番号 */
export const spotOf = (index: number) => -index - 1;
