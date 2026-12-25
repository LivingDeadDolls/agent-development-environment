/** コミットの履歴と、その図。項目の詳しい意味は crates/changes/src/history.rs */
import type { Commit } from './changes.ts';

/** コミットを指している名前 */
export interface Ref {
  kind: 'branch' | 'remote' | 'tag';
  name: string;
}

export interface Logged extends Commit {
  refs: Ref[];
}

export interface History {
  /** 今いるコミットと、ブランチ */
  head: string | null;
  branch: string | null;
  /** 新しいものから。子は、いつも親より先にある */
  commits: Logged[];
  /** まだ続きがある */
  more: boolean;
}

/** 図の線。at は、行の端での列（左から 0）。color は色の番号で、同じ枝は、同じ色が続く */
export interface Lane {
  at: number;
  color: number;
}

/** 図の 1 行。at と color は、コミットの点のもの */
export interface GraphRow extends Lane {
  commit: Logged;
  /** 上の端から下の端へ、まっすぐ通る線 */
  passes: Lane[];
  /** 上の端から、点に入る線 */
  joins: Lane[];
  /** 点から、下の端へ出る線 */
  forks: Lane[];
  /** 使う列の数 */
  width: number;
}

/** コミット（子が親より先に並んだもの）を、線でつないだ行にする。 */
export function graphOf(commits: Logged[]): GraphRow[] {
  /** 下へ続いている線。waits は、次に着くコミット */
  let lanes: ({ waits: string; color: number } | null)[] = [];
  let colors = 0;
  return commits.map((commit) => {
    const above = lanes;
    const lines = (joining: boolean) => above.flatMap((lane, at): Lane[] => (lane && (lane.waits === commit.id) === joining ? [{ at, color: lane.color }] : []));
    const [passes, joins] = [lines(false), lines(true)];
    const free = above.indexOf(null);
    const { at, color } = joins[0] ?? { at: free < 0 ? above.length : free, color: colors++ };
    const below = above.map((lane) => (lane?.waits === commit.id ? null : lane));
    below[at] = null;
    const forks = commit.parents.map((parent, i): Lane => {
      // もう、同じコミットを待っている線があれば、そこへつなぐ。1 つ目の親は、まっすぐ下へ
      const known = i ? below.findIndex((lane) => lane?.waits === parent) : at;
      const open = below.indexOf(null);
      const to = known >= 0 ? known : open < 0 ? below.length : open;
      below[to] ??= { waits: parent, color: i ? colors++ : color };
      return { at: to, color: below[to].color };
    });
    while (below.length && !below.at(-1)) below.pop();
    lanes = below;
    return { commit, at, color, passes, joins, forks, width: Math.max(above.length, below.length, at + 1) };
  });
}
