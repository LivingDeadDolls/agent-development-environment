import type { PickGroup, PickRow } from '../../components/PickDialog.svelte';
import type { Found, Source } from '../../app/sources.ts';
import { plain } from '../../domain/plain.ts';
import { guess, search, type Reading } from '../../domain/search.ts';

/** 1 つの見出しに出す数。いくつも見出しがあるときは、1 つの元のものが、ほかを下へ押しやらないように、少なくする */
const [ALONE, BESIDE] = [100, 6];
/** 打つ前の、1 つの見出しに出す数 */
const FIRST = 30;

export type Row = Found & PickRow;
/** 元 → 読んだもの */
export type Loaded = Record<string, Found[]>;
type Readings = ReadonlyMap<string, Reading>;

/** 番号も付けるのは、元が、同じ id のものを返しても、別の行として選べるように */
export const rowsOf = (source: string, found: Found[]): Row[] => found.map((one, i) => ({ ...one, id: `${source}.${i}.${one.id}`, deeper: !!one.next }));

/** 打った文字が、どれか 1 つの元だけから探す記号で始まるなら、その元と、続き。 */
export function parse(sources: Source[], query: string): { only: Source | undefined; word: string } {
  const typed = plain(query).trimStart();
  const only = sources.find(({ mark }) => mark && typed.startsWith(mark));
  return { only, word: (only ? typed.slice(only.mark!.length) : query).trim() };
}

/** 似た名前まで広げるのは、どの元にも 1 つも無いときだけ。広げると、打ったとおりのものの下に、関係の無いものが並ぶ。 */
function find(sources: Source[], loaded: Loaded, word: string, readings: Readings) {
  const all = sources.map((source) => ({ source, found: search(loaded[source.id] ?? [], word, readings) }));
  if (all.some(({ found }) => found.length)) return all.map(({ source, found }) => ({ source, score: found[0]?.score ?? 0, found: found.map(({ item }) => item) }));
  return sources.map((source) => ({ source, score: 0, found: guess(loaded[source.id] ?? [], word) }));
}

/**
 * 探す画面に並べるもの。いちばん合うものの入っている元から並べ、同じなら、元の順。asked は、打つたびに聞いたもの。
 * 出しきれない分は、選ぶと続きが出る行（名前は more）にまとめる。
 */
export function gather(sources: Source[], loaded: Loaded, asked: Loaded, query: string, readings: Readings, more: (count: number) => string): PickGroup<Row>[] {
  const { only, word } = parse(sources, query);
  const from = only ? [only] : sources;
  const all = (source: Source) => loaded[source.id] ?? [];
  const parts = word
    ? // 後から届くものは、下に足す（選ぼうとしている行を、動かさないように）
      [...find(from, loaded, word, readings).toSorted((a, b) => b.score - a.score), ...from.map((source) => ({ source, found: asked[source.id] ?? [] }))]
    : from.map((source) => ({ source, found: only ? all(source) : (source.first?.(all(source)) ?? []) }));
  const shown = parts.filter(({ found }) => found.length);
  const most = shown.length < 2 ? ALONE : word ? BESIDE : FIRST;
  return shown.map(({ source, found }) => {
    const title = source.title();
    // 複数の見出しから選ぶときは、その見出しの先頭から。すでに 1 つなら、見せた分の続きから
    const next = () => shown.length === 1 ? found.slice(most) : found;
    const rest: Found[] = found.length > most ? [{ id: 'more', label: more(found.length - most), icon: 'more', asking: title, next }] : [];
    return { title, rows: rowsOf(source.id, [...found.slice(0, most), ...rest]) };
  });
}
