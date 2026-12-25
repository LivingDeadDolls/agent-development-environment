/** レビューの記録。項目の詳しい意味は crates/changes/src/review.rs */
import type { Conflict } from './changes.ts';
import { LONG_LINE, type Colored, type DiffRow, type Line } from './patch.ts';

/** 行に付けたメモ */
export interface Note {
  id: number;
  path: string;
  /** 前の側（消した行）に付けた */
  old: boolean;
  /** 付けた行。両端を含む */
  from: number;
  to: number;
  /** 付けた行の中身 */
  quote: string;
  /** そのすぐ前とすぐ後の行。同じ中身の行（} など）と見分ける */
  before: string[];
  after: string[];
  text: string;
  /** エージェントに渡した時刻（1970 年からの秒）。まだなら null */
  sent: number | null;
}

export interface Review {
  /** 選んだ、起点のブランチ。選んでいなければ null */
  base: string | null;
  /** 前に見たときの、今いるブランチ。まだ見ていなければ null */
  branch: string | null;
  /** 打ちかけのコミットメッセージ */
  draft: string;
  /** 確認した差分の印（Patch の version） */
  viewed: string[];
  notes: Note[];
}

/** 記録にすること。意味は crates/changes の ReviewAct */
export type ReviewAct =
  | { do: 'base'; name: string | null }
  | { do: 'branch'; name: string }
  | { do: 'draft'; text: string }
  | { do: 'view'; version: string; on: boolean }
  | ({ do: 'note' } & Omit<Note, 'id' | 'sent'>)
  | { do: 'edit'; note: number; text: string }
  | { do: 'remove'; notes: number[] | null };

/** メモの番号 → 今の行（[始まり, 終わり]。両端を含む）。書き換えられて見つからなければ null。まだ聞いていないものは、入っていない */
export type Places = Record<number, [number, number] | null>;

/** メモを付ける行 */
export type Picked = Pick<Note, 'old' | 'from' | 'to' | 'quote' | 'before' | 'after'>;

/** 書いている途中のメモ。note は、直しているメモの番号で、新しいものなら null */
export type Writing = Picked & { note: number | null };

/** 差分の行と、その間に入れるもの。write は、メモを書く欄、conflict は、ぶつかった所の始まり */
export type ShownRow = DiffRow | { type: 'note'; note: Note } | { type: 'write' } | { type: 'conflict'; conflict: Conflict };

/** エージェントに渡す相手。動いているエージェントか会話のタブ（1.2 の形）か、新しく始めるエージェントのプラグイン。chat なら、ターミナルではなく会話で始める */
export type Recipient = { tab: string } | { agent: string; chat: boolean };

/** メモと一緒に覚える、前と後の行の数。crates/changes/src/review.rs の NEAR と同じ */
const NEAR = 3;

/** 行の範囲の書き方 */
export const rangeOf = (from: number, to: number): string => (from === to ? String(from) : `${from}-${to}`);

/** 差分の行の、片方の側。その側に無ければ null */
function lineOn(row: ShownRow, old: boolean): Line | null {
  const line = row.type === 'line' ? row.line : row.type === 'pair' ? (old ? row.pair.left : row.pair.right) : null;
  return line && (old ? line.old : line.new) !== null ? line : null;
}

/** a 番目から b 番目までの行のうち、old の側にあるもの。隠れている行はまたがない。1 つも無ければ null */
export function pickedIn(rows: ShownRow[], a: number, b: number, old: boolean): Picked | null {
  const by = b < a ? -1 : 1;
  const lines: Line[] = [];
  let i = a;
  for (; i !== b + by; i += by) {
    const row = rows[i];
    if (!row || row.type === 'gap') break;
    const line = lineOn(row, old);
    if (line) lines.push(line);
  }
  if (by < 0) lines.reverse();
  const [first, last] = [lines[0], lines.at(-1)];
  if (!first || !last) return null;
  const number = (line: Line) => (old ? line.old : line.new)!;
  const near = (at: number, step: 1 | -1): string[] => {
    const found: string[] = [];
    for (let row = rows[at]; row && row.type !== 'gap' && found.length < NEAR; row = rows[(at += step)]) {
      const line = lineOn(row, old);
      if (line) found.push(line.text);
    }
    return found;
  };
  // 選んだ範囲の、上と下の端（途中の隠れている行で止まっていれば、そこまで）
  const [top, bottom] = by > 0 ? [a, i - by] : [i - by, a];
  return { old, from: number(first), to: number(last), quote: lines.map(({ text }) => text).join('\n'), before: near(top - 1, -1).reverse(), after: near(bottom + 1, 1) };
}

/** ファイルの中身の、from 行目から to 行目まで（1 から。両端を含む）。 */
export function picked(text: string, from: number, to: number): Picked {
  const lines = text.split('\n');
  return { old: false, from, to, quote: lines.slice(from - 1, to).join('\n'), before: lines.slice(Math.max(0, from - 1 - NEAR), from - 1), after: lines.slice(to, to + NEAR) };
}

/** メモの、今の行。聞くまでは、付けたときの行 */
export const placeOf = (note: Note, places: Places): [number, number] | null => (note.id in places ? places[note.id]! : [note.from, note.to]);

/** メモを、付いている行のすぐ下に入れる。行が見つからないか、隠れているものは、入れない。書いている途中のものは、いつも入れる。 */
export function withNotes(rows: DiffRow[], notes: Note[], places: Places, writing: Writing | null): ShownRow[] {
  const below = new Map<number, ShownRow[]>();
  const put = (old: boolean, number: number, row: ShownRow) => {
    const at = rows.findIndex((one) => lineOn(one, old)?.[old ? 'old' : 'new'] === number);
    if (at >= 0 || row.type === 'write') below.set(at, [...(below.get(at) ?? []), row]);
  };
  for (const note of notes) {
    const place = placeOf(note, places);
    if (place && note.id !== writing?.note) put(note.old, place[1], { type: 'note', note });
  }
  if (writing) put(writing.old, writing.to, { type: 'write' });
  return below.size ? [...(below.get(-1) ?? []), ...rows.flatMap((row, i) => [row, ...(below.get(i) ?? [])])] : rows;
}

/** ぶつかった所の始まりの行のすぐ上に、選ぶ欄を入れる。 */
export function withConflicts(rows: ShownRow[], conflicts: Conflict[]): ShownRow[] {
  const at = new Map(conflicts.map((conflict) => [conflict.line, conflict]));
  return at.size ? rows.flatMap((row): ShownRow[] => (at.has(lineOn(row, false)?.new ?? 0) ? [{ type: 'conflict', conflict: at.get(lineOn(row, false)!.new!)! }, row] : [row])) : rows;
}

/** 並んだ範囲のうち、at を含むものを返すもの。at は、増やしながら聞く */
function walk<T extends readonly [number, number, ...unknown[]]>(ranges: readonly T[]): (at: number) => T | null {
  let i = 0;
  return (at) => {
    while (i < ranges.length && ranges[i]![1] <= at) i++;
    return i < ranges.length && ranges[i]![0] <= at ? ranges[i]! : null;
  };
}

/** 行を、色の付け方の同じかたまりに分ける。part は、前か後と違う所、word は、探している文字（小文字）、colored は、コードの色分け（前から）。 */
export function piecesOf(text: string, part: [number, number] | null, word: string, colored: Colored[] = []): { text: string; changed: boolean; hit: boolean; name: string | null }[] {
  if (text.length > LONG_LINE) [word, colored] = ['', []];
  const hits: [number, number][] = [];
  const low = text.toLowerCase();
  // 小文字にすると長さの変わる文字があると、場所がずれる
  if (word && low.length === text.length) for (let at = low.indexOf(word); at >= 0; at = low.indexOf(word, at + word.length)) hits.push([at, at + word.length]);
  const [changed, hit, color] = [walk(part ? [part] : []), walk(hits), walk(colored)];
  const colors = colored.flatMap(([from, to]) => [from, to]).filter((at) => at < text.length);
  const edges = [...new Set([0, ...(part ?? []), ...hits.flat(), ...colors, text.length])].sort((a, b) => a - b);
  return edges.slice(0, -1).map((from, i) => ({ text: text.slice(from, edges[i + 1]), changed: !!changed(from), hit: !!hit(from), name: color(from)?.[2] ?? null }));
}

/** 探している文字（小文字）のある行の番号。左右に並べて、どちらも同じ行なら、1 つに数える */
export const hitsIn = (rows: ShownRow[], word: string): number[] =>
  word ? rows.flatMap((row, i) => ([lineOn(row, true), lineOn(row, false)].some((line) => line?.text.toLowerCase().includes(word)) ? [i] : [])) : [];
