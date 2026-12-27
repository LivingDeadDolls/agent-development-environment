/** 差分。項目の詳しい意味は crates/changes/src/diff.rs */
import type { ChangedFile } from './changes.ts';

/** 何と何を比べるか。branch は、起点のブランチ（base。無ければ、既定のもの）と分かれてからの全部 */
export type Scope = { kind: 'uncommitted' } | { kind: 'staged' } | { kind: 'unstaged' } | { kind: 'branch'; base: string | null } | { kind: 'commit'; id: string };

/** 比べる片方の側。中身は見ずに、core に返す */
export type Point = { tree: string } | 'index' | 'work';

/** 比べて違うファイル */
export interface Listing {
  from: Point;
  to: Point;
  files: ChangedFile[];
  /** 多すぎて、入っていない数 */
  more: number;
}

/** ファイル 1 つの差分 */
export interface Patch {
  hunks: Hunk[];
  binary: boolean;
  /** 大きすぎて、途中までしか入っていない */
  cut: boolean;
  /** ファイルの種類（100755 は実行できるファイル、120000 はリンク）が変わったときの、前と後 */
  modes: [string, string] | null;
  /** 中身の印。同じ差分なら、いつも同じ */
  version: string;
}

/** 続いた変更のひとまとまり */
export interface Hunk {
  old: number;
  new: number;
  /** 入っている関数など */
  title: string;
  /** 1 文字目が、同じ行は空白、足した行は +、消した行は -。\ で始まるものは、すぐ上の行の終わりに改行が無いこと */
  lines: string[];
}

/** 画面に出す 1 行。old と new は、それぞれの側での行の番号。無い側は null */
export interface Line {
  kind: 'same' | 'add' | 'remove';
  old: number | null;
  new: number | null;
  text: string;
  /** 終わりに改行が無い */
  open: boolean;
}

/** まとまりの間の、変わっていない行 */
export interface Gap {
  /** 前と後の、始まりの行 */
  old: number;
  new: number;
  /** 行の数。ファイルの終わりまでで、まだ分からなければ null */
  count: number | null;
  /** 次のまとまりの、入っている関数など */
  title: string;
}

/** 左右に並べた 1 行。片方だけの行は、もう片方が null */
export interface Pair {
  left: Line | null;
  right: Line | null;
}

/** ペインの data。path が変わるか turn が増えると、そのファイルへ動く */
export interface DiffData {
  scope: Scope;
  path?: string | null;
  turn?: number;
}

const KINDS = ['uncommitted', 'staged', 'unstaged', 'branch', 'commit'];
/** CLI からは何でも渡せるので、形を確かめる。 */
export function diffData(data: unknown): DiffData {
  const { scope, path, turn } = (typeof data === 'object' && data !== null ? data : {}) as Partial<DiffData>;
  const known =
    typeof scope === 'object' &&
    scope !== null &&
    KINDS.includes(scope.kind) &&
    (scope.kind !== 'commit' || typeof scope.id === 'string') &&
    (scope.kind !== 'branch' || scope.base == null || typeof scope.base === 'string');
  return { scope: known ? scope : { kind: 'uncommitted' }, path: typeof path === 'string' ? path : null, turn: typeof turn === 'number' ? turn : 0 };
}

export const sameScope = (a: Scope, b: Scope): boolean => JSON.stringify(a) === JSON.stringify(b);

/** まとまりを、行にする。 */
export function linesOf(hunk: Hunk): Line[] {
  let [old, now] = [hunk.old, hunk.new];
  const lines: Line[] = [];
  for (const line of hunk.lines) {
    const text = line.slice(1);
    if (line[0] === '\\') lines.at(-1)!.open = true;
    else if (line[0] === '+') lines.push({ kind: 'add', old: null, new: now++, text, open: false });
    else if (line[0] === '-') lines.push({ kind: 'remove', old: old++, new: null, text, open: false });
    else lines.push({ kind: 'same', old: old++, new: now++, text, open: false });
  }
  return lines;
}

/** 後ろの、変わっていない行が、これより少なければ、ファイルの終わりまで出ている（git は、前後 3 行を付ける） */
const AROUND = 3;

/** まとまりの前（最後は、後ろ）にある、変わっていない行。after は、後の側のファイルの行の数。分からなければ null */
export function gapsOf(hunks: Hunk[], after: number | null, groups = hunks.map(linesOf)): (Gap | null)[] {
  let [old, now] = [1, 1];
  let ended = false;
  const gaps: (Gap | null)[] = [];
  for (const [i, hunk] of hunks.entries()) {
    const count = Math.max(hunk.new - now, hunk.old - old, 0);
    gaps.push(count ? { old, new: now, count, title: hunk.title } : null);
    const lines = groups[i]!;
    old = Math.max(hunk.old, 1) + lines.filter((line) => line.old !== null).length;
    now = Math.max(hunk.new, 1) + lines.filter((line) => line.new !== null).length;
    ended = lines.slice(-AROUND).some(({ kind, open }) => kind !== 'same' || open) || lines.length < AROUND;
  }
  const rest = after === null ? null : Math.max(after - now + 1, 0);
  return [...gaps, hunks.length && !ended && rest !== 0 ? { old, new: now, count: rest, title: '' } : null];
}

/** 続けて消した行と足した行を、左右に並べる。 */
export function pairsOf(lines: Line[]): Pair[] {
  const pairs: Pair[] = [];
  let [removed, added]: [Line[], Line[]] = [[], []];
  const flush = () => {
    for (let i = 0; i < Math.max(removed.length, added.length); i++) pairs.push({ left: removed[i] ?? null, right: added[i] ?? null });
    [removed, added] = [[], []];
  };
  for (const line of lines) {
    if (line.kind === 'remove') removed.push(line);
    else if (line.kind === 'add') added.push(line);
    else {
      flush();
      pairs.push({ left: line, right: line });
    }
  }
  flush();
  return pairs;
}

/** これより長い行は、変わった所を探さない（時間がかかり、見ても分からない） */
const LONG = 1000;
/** 短い行では部分文字列を作るよりも、端から直接比べるほうが速い */
const SHORT = 24;

/** 端から同じ部分の長さ。長い行を 1 文字ずつ比べず、まだ確かめていない範囲を半分ずつ調べる。 */
function commonLength(before: string, after: string, side: 'start' | 'end', limit: number): number {
  const at = side === 'start' ? 0 : -1;
  if (!limit || before.at(at) !== after.at(at)) return 0;
  let length = 1;
  while (length < limit) {
    const mid = Math.ceil((length + limit) / 2);
    const same = side === 'start'
      ? before.startsWith(after.slice(length, mid), length)
      : before.endsWith(after.slice(after.length - mid, after.length - length), before.length - length);
    if (same) length = mid;
    else limit = mid - 1;
  }
  return length;
}

/** 並んだ 2 行の、違う所だけの範囲（[始まり, 終わり]）。前後の同じ所を除く。ほとんど違えば null（行の全部が違うとみなす） */
export function changedPart(before: string, after: string): { before: [number, number]; after: [number, number] } | null {
  if (before === after || before.length > LONG || after.length > LONG) return null;
  const least = Math.min(before.length, after.length);
  let start = 0;
  let end = 0;
  if (least <= SHORT) {
    while (start < least && before[start] === after[start]) start++;
    while (end < least - start && before[before.length - 1 - end] === after[after.length - 1 - end]) end++;
  } else {
    start = commonLength(before, after, 'start', least);
    end = commonLength(before, after, 'end', least - start);
  }
  // 絵文字などの、2 つで 1 文字になるものを、途中で切らない
  if (start && /[\ud800-\udbff]/.test(before[start - 1]!)) start--;
  if (end && /[\udc00-\udfff]/.test(before[before.length - end]!)) end--;
  // 共通部分に文字・数字が UTF-16 で 2 単位あれば十分（補助平面の文字なら 1 つ）。
  if (start + end < 2) return null;
  const same = before.slice(0, start) + before.slice(before.length - end);
  const letterOrNumber = /[\p{L}\p{N}]/gu;
  const first = letterOrNumber.exec(same);
  if (!first || (first[0].length === 1 && !letterOrNumber.test(same))) return null;
  return { before: [start, before.length - end], after: [start, after.length - end] };
}

/** 隠れている行のうち、開いた所。後の側の行の番号で、両端を含む */
export interface Opened {
  from: number;
  to: number;
}

/** 並んだ 2 行の、違う所。無ければ null */
type Part = [number, number] | null;

/** 画面に出す 1 行。pair は、左右に並べたもの。gap は、隠れている行のまとまり */
export type DiffRow = { type: 'line'; line: Line; part: Part } | { type: 'pair'; pair: Pair; left: Part; right: Part } | { type: 'gap'; gap: Gap };

/** 行の終わりの CR は、片方だけにあるときのほかは、見せない。 */
function trimEnds({ left, right }: Pair): Pair {
  const cr = (line: Line | null) => !!line?.text.endsWith('\r');
  if (left && right && left !== right && cr(left) !== cr(right)) return { left, right };
  const trim = <T extends Line | null>(line: T): T => (line && cr(line) ? { ...line, text: line.text.slice(0, -1) } : line);
  const first = trim(left);
  return { left: first, right: left === right ? first : trim(right) };
}

/** 差分を、画面に出す行にする。split なら、左右に並べる。text は、後の側のファイルの行の全部（まだ読んでいなければ null）で、opened の所を見せるのに使う。 */
export function diffRows(patch: Patch, split: boolean, opened: Opened[] = [], text: string[] | null = null): DiffRow[] {
  const rows: DiffRow[] = [];
  const same = (line: Line) => rows.push(split ? { type: 'pair', pair: { left: line, right: line }, left: null, right: null } : { type: 'line', line, part: null });
  const hidden = (gap: Gap | null) => {
    if (!gap) return;
    const last = gap.count === null ? Infinity : gap.new + gap.count - 1;
    let at = gap.new;
    const shown = text ? opened.map(({ from, to }) => ({ from: Math.max(from, gap.new), to: Math.min(to, last, text.length) })).filter(({ from, to }) => from <= to) : [];
    const rest = (to: number) => to >= at && rows.push({ type: 'gap', gap: { ...gap, old: gap.old + at - gap.new, new: at, count: to === Infinity ? null : to - at + 1 } });
    for (const { from, to } of shown.sort((a, b) => a.from - b.from)) {
      if (from > at) rest(from - 1);
      for (let now = Math.max(from, at); now <= to; now++) same(trimEnds({ left: { kind: 'same', old: gap.old + now - gap.new, new: now, text: text![now - 1]!, open: false }, right: null }).left!);
      at = Math.max(at, to + 1);
    }
    rest(last);
  };
  const groups = patch.hunks.map(linesOf);
  const gaps = gapsOf(patch.hunks, text?.length ?? null, groups);
  groups.forEach((all, i) => {
    hidden(gaps[i] ?? null);
    const lines = split ? null : new Map<Line, { line: Line; part: Part }>();
    for (const pair of pairsOf(all)) {
      const { left, right } = trimEnds(pair);
      const part = left?.kind === 'remove' && right?.kind === 'add' ? changedPart(left.text, right.text) : null;
      if (split) rows.push({ type: 'pair', pair: { left, right }, left: part?.before ?? null, right: part?.after ?? null });
      if (pair.left) lines?.set(pair.left, { line: left!, part: part?.before ?? null });
      if (pair.right && pair.right !== pair.left) lines?.set(pair.right, { line: right!, part: part?.after ?? null });
    }
    if (lines) for (const line of all) rows.push({ type: 'line', ...lines.get(line)! });
  });
  hidden(gaps[patch.hunks.length] ?? null);
  return rows;
}

type Row = DiffRow | { type: 'note' | 'write' };
export const isChanged = (row: Row): boolean => (row.type === 'line' ? row.line.kind !== 'same' : row.type === 'pair' && row.pair.left !== row.pair.right);

/** from を含めず、次か前の変更箇所の始まりを探す。間に入ったメモでは分けない。 */
export function changeIn(rows: Row[], from: number, by: 1 | -1): number | undefined {
  const start = by === 1 ? Math.max(0, from + 1) : Math.min(rows.length - 1, from - 1);
  for (let i = start; i >= 0 && i < rows.length; i += by) {
    if (!isChanged(rows[i]!)) continue;
    let before = i - 1;
    while (rows[before]?.type === 'note' || rows[before]?.type === 'write') before--;
    if (before < 0 || !isChanged(rows[before]!)) return i;
  }
}
