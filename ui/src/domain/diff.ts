/** 差分の 1 行。gap は、変わっていない行を飛ばした所 */
export interface DiffLine {
  kind: 'same' | 'add' | 'remove' | 'gap';
  text: string;
}

/** 変わった所の前後に見せる行数 */
const AROUND = 3;
/** これより多くの組を比べるなら、まとめて消して、まとめて足したことにする（時間がかかるため） */
const CELLS = 4_000_000;

const linesOf = (text: string): string[] => (text === '' ? [] : text.replace(/\n$/, '').split('\n'));

/** 前と後の文字から、変わった行と、その前後の行を並べる。before が null なら、新しいファイル。 */
export function diffLines(before: string | null, after: string): DiffLine[] {
  const [a, b] = [linesOf(before ?? ''), linesOf(after)];
  let start = 0;
  while (start < a.length && start < b.length && a[start] === b[start]) start++;
  let end = 0;
  while (end < a.length - start && end < b.length - start && a[a.length - 1 - end] === b[b.length - 1 - end]) end++;
  const same = (text: string): DiffLine => ({ kind: 'same', text });
  const all = [...a.slice(0, start).map(same), ...changed(a.slice(start, a.length - end), b.slice(start, b.length - end)), ...a.slice(a.length - end).map(same)];
  return trimmed(all);
}

/** 共通の行が一番長くなるように並べる（LCS）。 */
function changed(a: string[], b: string[]): DiffLine[] {
  const removed = (text: string): DiffLine => ({ kind: 'remove', text });
  const added = (text: string): DiffLine => ({ kind: 'add', text });
  if (a.length * b.length > CELLS || !a.length || !b.length) return [...a.map(removed), ...b.map(added)];
  const width = b.length + 1;
  /** a の i 行目からと b の j 行目からの、共通の行の数 */
  const common = new Uint32Array((a.length + 1) * width);
  for (let i = a.length - 1; i >= 0; i--)
    for (let j = b.length - 1; j >= 0; j--) common[i * width + j] = a[i] === b[j] ? common[(i + 1) * width + j + 1]! + 1 : Math.max(common[(i + 1) * width + j]!, common[i * width + j + 1]!);
  const lines: DiffLine[] = [];
  let [i, j] = [0, 0];
  while (i < a.length || j < b.length) {
    if (i < a.length && j < b.length && a[i] === b[j]) {
      lines.push({ kind: 'same', text: a[i++]! });
      j++;
    } else if (j === b.length || (i < a.length && common[(i + 1) * width + j]! >= common[i * width + j + 1]!)) lines.push(removed(a[i++]!));
    else lines.push(added(b[j++]!));
  }
  return lines;
}

/** 変わった所から離れた行を除く。 */
function trimmed(lines: DiffLine[]): DiffLine[] {
  const near = new Set(lines.flatMap(({ kind }, i) => (kind === 'same' ? [] : Array.from({ length: 2 * AROUND + 1 }, (_, k) => i - AROUND + k))));
  return lines.flatMap((line, i): DiffLine[] => (near.has(i) ? [line] : near.has(i - 1) && i < lines.length - 1 ? [{ kind: 'gap', text: '' }] : []));
}
