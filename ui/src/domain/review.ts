/** レビューの記録。項目の詳しい意味は crates/changes/src/review.rs */
import type { ChangedFile } from './changes.ts';
import type { DiffRow, Line } from './patch.ts';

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

/** メモの無いファイルは、読み直しても同じ空の一覧を返し、行を描き直させない。 */
const NO_NOTES: readonly Note[] = [];

/** メモをパスごとに分け、ファイルから引けるようにする。places が null なら作業中の差分で、行を見失ったものも出す。 */
export function notesByPath(notes: Note[]) {
  const byPath = new Map<string, number[]>();
  notes.forEach(({ path }, i) => {
    const key = path.normalize('NFC');
    const indices = byPath.get(key);
    if (indices) indices.push(i);
    else byPath.set(key, [i]);
  });
  return (file: ChangedFile, places: Places | null): readonly Note[] => {
    if (!byPath.size) return NO_NOTES;
    const now = byPath.get(file.path.normalize('NFC'));
    const old = file.kind === 'renamed' && file.old !== null ? byPath.get(file.old.normalize('NFC')) : undefined;
    // 改名の前後に付いたものは元の一覧順に戻す。濁点の書き方だけが違えば同じ一覧なので、重ねない。
    const indices = now && old && now !== old ? [...now, ...old].sort((a, b) => a - b) : now ?? old;
    if (!indices) return NO_NOTES;
    const found = indices.map((i) => notes[i]!);
    return places ? found.filter(({ id }) => places[id]) : found;
  };
}

/** メモを付ける行 */
export type Picked = Pick<Note, 'old' | 'from' | 'to' | 'quote' | 'before' | 'after'>;

/** 書いている途中のメモ。note は、直しているメモの番号で、新しいものなら null */
export type Writing = Picked & { note: number | null };

/** 差分の行と、その下に入れるもの。write は、メモを書く欄 */
export type ShownRow = DiffRow | { type: 'note'; note: Note } | { type: 'write' };

/** エージェントに渡す相手。動いているエージェントのタブ（1.2 の形）か、新しく始めるエージェントのプラグイン */
export type Recipient = { tab: string } | { agent: string };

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

/** メモの、今の行。聞くまでは、付けたときの行 */
export const placeOf = (note: Note, places: Places): [number, number] | null => (note.id in places ? places[note.id]! : [note.from, note.to]);

/** メモを、付いている行のすぐ下に入れる。行が見つからないか、隠れているものは、入れない。書いている途中のものは、いつも入れる。 */
export function withNotes(rows: DiffRow[], notes: readonly Note[], places: Places, writing: Writing | null): ShownRow[] {
  const below = new Map<number, ShownRow[]>();
  if (!notes.length && !writing) return rows;
  const left = new Map<number, number>();
  const right = new Map<number, number>();
  const pending: { side: Map<number, number>; number: number; row: ShownRow }[] = [];
  const put = (old: boolean, number: number, row: ShownRow) => {
    const side = old ? left : right;
    side.set(number, -1);
    pending.push({ side, number, row });
  };
  for (const note of notes) {
    const place = placeOf(note, places);
    if (place && note.id !== writing?.note) put(note.old, place[1], { type: 'note', note });
  }
  if (writing) put(writing.old, writing.to, { type: 'write' });
  if (!pending.length) return rows;

  // メモのある行番号だけ、最初に現れる位置を覚える。
  for (let i = 0; i < rows.length; i++) {
    const row = rows[i]!;
    const old = lineOn(row, true)?.old;
    const now = lineOn(row, false)?.new;
    if (old != null && left.get(old) === -1) left.set(old, i);
    if (now != null && right.get(now) === -1) right.set(now, i);
  }
  // 左右が同じ行に並んでも、メモの順を保つ。書く欄だけは行が無ければ先頭に置く。
  for (const { side, number, row } of pending) {
    const at = side.get(number)!;
    if (at < 0 && row.type !== 'write') continue;
    const group = below.get(at);
    if (group) group.push(row);
    else below.set(at, [row]);
  }
  if (!below.size) return rows;
  const shown = below.get(-1) ?? [];
  for (let i = 0; i < rows.length; i++) {
    shown.push(rows[i]!);
    const group = below.get(i);
    if (group) for (const item of group) shown.push(item);
  }
  return shown;
}
