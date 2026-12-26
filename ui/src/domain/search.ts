import { plain } from './plain.ts';

/** 探されるもの。 */
export interface Sought {
  label: string;
  /** 名前の次に見るもの（場所など） */
  detail?: string;
  /** 画面には出さない、別の言い方（空白で区切る） */
  words?: string;
}

/** 日本語の読み。ローマ字で、starts は単語の始まりの位置 */
export interface Reading {
  text: string;
  starts: number[];
}

/** 比べる形。plain に加えて、カタカナとひらがなを、同じとみなす。長さは plain と同じ */
const fold = (text: string) => plain(text).replace(/[\u30a1-\u30f6]/g, (kana) => String.fromCharCode(kana.charCodeAt(0) - 0x60));

/** 1 文字打つたびに、全部を直し直さないように覚えておく。raw は plain、all は fold */
const known = new Map<string, { raw: string; all: string }>();
function folded(text: string): { raw: string; all: string } {
  let found = known.get(text);
  if (!found) {
    if (known.size > 100_000) known.clear();
    known.set(text, (found = { raw: plain(text), all: fold(text) }));
  }
  return found;
}

/** U+3041 から順の、かなのローマ字。x で始まるものは、小さい字 */
const KANA =
  'xa a xi i xu u xe e xo o ka ga ki gi ku gu ke ge ko go sa za si zi su zu se ze so zo ta da ti di xtu tu du te de to do na ni nu ne no ha ba pa hi bi pi hu bu pu he be pe ho bo po ma mi mu me mo xya ya xyu yu xyo yo ra ri ru re ro xwa wa wi we wo n vu xka xke'.split(' ');

/** かなとローマ字を、そろえたローマ字にする。ほかの文字は消える */
export function roman(text: string): string {
  if (/^\d+$/.test(text)) return text;
  let latin = text;
  if (/[^a-z0-9]/.test(text)) {
    latin = fold(text)
      .replace(/[\u3041-\u3096]/g, (kana) => KANA[kana.charCodeAt(0) - 0x3041])
      .normalize('NFD')
      // macOS が出す、小さい字の書き方（u~indou）
      .replace(/u~/g, 'ux')
      .replace(/[^a-z0-9]/g, '');
  }
  // 小さい字（っ、ゃ など）があるときだけ、前後の字と合わせる
  if (latin.includes('x')) {
    latin = latin
      .replace(/xtu(?=([a-z]))/g, '$1')
      .replace(/xtu/g, '')
      .replace(/([a-z])ix(?=y)/g, '$1')
      .replace(/(^|[aeion])ux(?=[aeio])/g, '$1w')
      .replace(/[aeiou]x(?=[aeiou])/g, '');
  }
  // ローマ字の書き方の違い（shi と si、tsu と tu、ō と ou など）を、上から順にそろえる
  return latin
    .replace(/sh(?=i)/g, 's')
    .replace(/sh/g, 'sy')
    .replace(/ch(?=i)/g, 't')
    .replace(/ch/g, 'ty')
    .replace(/c(?=t)/g, 't')
    .replace(/ts/g, 't')
    .replace(/d(?=[jz])/g, '')
    .replace(/j(?=i)/g, 'z')
    .replace(/jy?/g, 'zy')
    .replace(/f/g, 'h')
    .replace(/wo/g, 'o')
    .replace(/d(?=[iu])/g, 'z')
    .replace(/n+/g, 'n')
    .replace(/ou|oo/g, 'o')
    .replace(/([aeiu])\1/g, '$1')
    // macOS は「日本」を「にっぽん」と読む
    .replace(/nippon/g, 'nihon');
}

/** macOS が出した読み（`rogu in wo naosu` のような、単語ごとのローマ字）を、探せる形にする。 */
export const readingOf = (words: string) => readWords(words, roman);

/** 1 回の返事の中だけで、同じ単語の読みを使い回す。覚える単語は名前の数まで。 */
export function readingsOf(lines: readonly string[]): Reading[] {
  if (lines.length < 2) return lines.map(readingOf);
  const byWord = new Map<string, string>();
  function spell(word: string): string {
    const found = byWord.get(word);
    if (found !== undefined) return found;
    const text = roman(word);
    if (byWord.size < lines.length) byWord.set(word, text);
    return text;
  }
  return lines.map((line) => readWords(line, spell));
}

function readWords(words: string, spell: (word: string) => string): Reading {
  const reading: Reading = { text: '', starts: [] };
  for (const raw of words.split(/\s+/)) {
    const word = spell(raw);
    if (!word) continue;
    reading.starts.push(reading.text.length);
    reading.text += word;
  }
  return reading;
}

/** 読みを聞く意味のある文字か */
export const isJapanese = (text: string) => /[\u3040-\u30ff\u3400-\u9fff\uf900-\ufaff]/.test(text);

/** 見つかった所の良さ。全部 4、先頭 3、単語の先頭 2、途中 1、無ければ 0 */
type Place = 0 | 1 | 2 | 3 | 4;

/** 文字の種類。替わる所を、単語の始まりとみなす（日本語は、空白で区切らない） */
const kind = (letter: string) => (/[\u3041-\u309f]/.test(letter) ? 1 : /[\u30a0-\u30ff]/.test(letter) ? 2 : /[\u3400-\u9fff]/.test(letter) ? 3 : /[\p{L}\p{N}]/u.test(letter) ? 4 : 0);

function placeIn(text: string, word: string): Place {
  const { raw, all } = folded(text);
  if (all === word) return 4;
  let at = all.indexOf(word);
  if (at <= 0) return at < 0 ? 0 : 3;
  // カタカナとひらがなの境目は、そろえる前の文字で見る
  for (; at >= 0; at = all.indexOf(word, at + 1)) if (kind(raw[at]) !== kind(raw[at - 1])) return 2;
  return 1;
}

/** 読みは、単語の始まりからだけ見る（どこからでもよいと、短い言葉が何にでも当たる） */
function placeInReading({ text, starts }: Reading, word: string): Place {
  if (text === word) return 4;
  const at = starts.findIndex((start) => text.startsWith(word, start));
  return at < 0 ? 0 : at === 0 ? 3 : 2;
}

/** 打ち間違いを許しても、そのまま残る部分があるか、先に調べられるようにする。 */
function forGuess(word: string) {
  const allowed = Math.min(2, Math.floor(word.length / (/^[\x20-\x7e]+$/.test(word) ? 4 : 3)));
  // 許す数より 1 つ多くに分ける。間を 1 文字ずつ空けると、隣どうしの入れ替わりでも、1 回の間違いで崩れるのは 1 か所だけ。
  const count = allowed + 1;
  const start = (i: number) => Math.floor(((word.length + 1) * i) / count);
  const parts = Array.from({ length: count }, (_, i) => word.slice(start(i), start(i + 1) - 1));
  return { word, allowed, parts };
}

/** 打ち間違い（1 文字の違い・抜け・余り・隣どうしの入れ替わり）を、長さに応じて許して、text のどこかにあるか。 */
function nearly(text: string, { word, allowed, parts }: ReturnType<typeof forGuess>): boolean {
  if (text.length < word.length - allowed || !parts.some((part) => text.includes(part))) return false;
  // 行は word の文字、列は text の文字まで見たときの、違いの数。text のどこから始めてもよいので、初めの行は全部 0
  let [before, last]: number[][] = [[], Array(text.length + 1).fill(0)];
  for (let i = 1; i <= word.length; i++) {
    const now = [i];
    for (let j = 1; j <= text.length; j++) {
      now[j] = Math.min(last[j - 1] + Number(word[i - 1] !== text[j - 1]), last[j] + 1, now[j - 1] + 1);
      if (i > 1 && word[i - 1] === text[j - 2] && word[i - 2] === text[j - 1]) now[j] = Math.min(now[j], before[j - 2] + 1);
    }
    [before, last] = [last, now];
  }
  return Math.min(...last) <= allowed;
}

/** 打った文字を、空白で区切った言葉に分ける。`"…"` で囲んだものは、空白も含めて 1 つ */
const wordsOf = (query: string) => (fold(query).match(/"[^"]*"?|[^\s"]+/g) ?? []).map((word) => word.replaceAll('"', '')).filter(Boolean);

/**
 * 全部の言葉が見つかるものを、点の高い順（同じ点なら、元の順）に返す。
 * readings は、名前の読み。まだ聞いていないものは、読みでは見つからない。
 */
export function search<T extends Sought>(items: readonly T[], query: string, readings: ReadonlyMap<string, Reading> = new Map()): { item: T; score: number }[] {
  // 漢字の混じった言葉は、読みでは探さない
  const words = wordsOf(query).map((word) => ({ word, sound: /[\u3400-\u9fff]/.test(word) ? '' : roman(word) }));
  const place = ({ label, detail, words: more }: T, word: string, sound: string) => {
    const reading = sound.length > 1 && readings.get(label);
    return Math.max(
      placeIn(label, word) * 8,
      reading ? placeInReading(reading, sound) * 6 : 0,
      ...(more?.split(' ') ?? []).map((one) => placeIn(one, word) * 5),
      detail ? placeIn(detail, word) * 2 : 0,
    );
  };
  const found: { item: T; score: number }[] = [];
  for (const item of items) {
    const places = words.map(({ word, sound }) => place(item, word, sound));
    if (places.length && places.every(Boolean)) found.push({ item, score: places.reduce((sum, one) => sum + one, 0) / places.length });
  }
  return found.toSorted((a, b) => b.score - a.score);
}

/** よく合う順に返す。1 つも無ければ、打ち間違いとみなして探し直す。 */
export function find<T extends Sought>(items: readonly T[], query: string, readings?: ReadonlyMap<string, Reading>): T[] {
  const found = search(items, query, readings);
  return found.length ? found.map(({ item }) => item) : guess(items, query);
}

/** 打ち間違いとみなして、似た名前のものを探す。search で 1 つも見つからなかったときに使う。 */
export function guess<T extends Sought>(items: readonly T[], query: string): T[] {
  const words = wordsOf(query).map(forGuess);
  if (!words.length || words.some(({ allowed }) => !allowed)) return [];
  return items.filter(({ label, words: more = '' }) => words.every((word) => nearly(folded(label).all, word) || nearly(folded(more).all, word)));
}
