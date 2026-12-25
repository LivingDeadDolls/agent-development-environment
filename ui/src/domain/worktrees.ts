import type { Worktree } from './workspace.ts';

const DAY = 24 * 60 * 60;

/** 最後に使ってからの日数。now はミリ秒。 */
export const daysSince = (used: number, now: number): number => Math.max(0, Math.floor((now / 1000 - used) / DAY));

/** 選んで消せるか。動いているものと、失うものを移せないものは選べない。 */
export const isRemovable = ({ busy, problem, saveable }: Worktree): boolean => !busy && (problem === null || saveable);

/** もういらないと見てよいか。作ったばかりのもの（まだ何もしていない）は、取り込み済みと見分けられないので除く。 */
export const isDone = (one: Worktree, now: number): boolean => one.merged && one.problem === null && !one.busy && daysSince(one.used, now) > 0;

/** その日数使わなければ自動で消す、としたときに、今もう当てはまるものの数。project が null なら、全部のプロジェクトのもの。 */
export const countIdle = (all: Worktree[], days: number, project: number | null, now: number): number => all.filter((one) => one.idle && daysSince(one.used, now) >= days && (project === null || one.project === project)).length;

/** いらなそうな順。取り込み済み、まだのもの、失うものがあるもの、消せないもの。同じなら、使っていないものから。 */
export function inOrder(all: Worktree[]): Worktree[] {
  const rank = (one: Worktree) => (!isRemovable(one) ? 3 : one.problem ? 2 : one.merged ? 0 : 1);
  return all.toSorted((a, b) => rank(a) - rank(b) || a.used - b.used);
}
