import { plain } from './project-filter.ts';

/** 打った文字で始まる行の番号。now は今の行。同じ文字だけを打ったときは、次の行へ順に進む。無ければ -1。 */
export function findTyped(labels: string[], typed: string, now: number): number {
  const word = plain(typed);
  const same = [...word].every((c) => c === word[0]);
  const start = same ? word[0] : word;
  const order = labels.map((_, i) => (now + (same ? 1 : 0) + i + labels.length) % labels.length);
  return order.find((i) => plain(labels[i]).startsWith(start)) ?? -1;
}
