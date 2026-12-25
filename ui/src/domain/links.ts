/** 文字列の中のリンク。start と end は、文字列の中の位置（end は含まない） */
export interface FoundLink {
  start: number;
  end: number;
  /** 開く相手。URL か、書かれたとおりのパス（行番号は除く） */
  target: string;
  /** パスに付いている行と桁。無ければ空 */
  at: number[];
}

/** ホストとポートは、日本語などの文字の手前で終わる（「http://localhost:5173を開く」のように、空白なしで文が続く）。パスには入ってよい */
const URL_TEXT = /https?:\/\/[^\s"'`<>|\\^{}/\u0080-\uffff]+(?:\/[^\s"'`<>|\\^{}、。，．「」『』（）【】]*)?/gi;
/** 語の区切り。空白のほかは、パスに入らないとみなす */
const { source: GAP } = /\s"'`<>|、。「」『』（）【】/;
/** 名前の途中とみなす文字。ほかの記号（かっこ、=、* など）は、名前に入ることも、名前に接しているだけのこともある */
const NAME = String.raw`\w./~%+\-\x80-\uffff`;
/** パスが始まりうる所（語の始まり、記号の後、git diff の a/ と b/ の後、日本語に続く英数字）と、終わりうる所。どちらも、間違いでもよい。本当にあるかで決める */
const STARTS = new RegExp(String.raw`(?:(?<![${NAME}])|(?<=[${GAP}]|(?:^|\s)[ab]/))(?=[^${GAP}])|(?<=[^\0-\x7f])(?=[\w./~])`, 'g');
const ENDS = new RegExp(String.raw`(?<=[^${GAP}])(?:(?=\.*(?![${NAME}]))|(?=[${GAP}]))|(?<=[\w/])(?=[^\0-\x7f])`, 'g');
/** 名前に空白の入ったパスのために、8 つまでの空白をまたぐ */
const REACH = new RegExp(String.raw`[^${GAP}]+(?:\s[^${GAP}]+){0,8}`, 'y');
/**
 * パスのすぐ後ろの、行と桁（:12、:12:3、:12-20、(12,3)、#L12、Python などの「", line 12」）。後に文が続いてもよい（grep の「a.rs:12:文」）。
 * grep の「a.log:12:30:45 文」と「a.log:2026-12-25 文」は、時刻と日付
 */
const PLACE = /(?!:\d\d:\d\d:\d\d(?!\d))(?::(\d{1,9})(?::(\d{1,9}))?(?:-\d+)?|\((\d{1,9})(?:, ?(\d{1,9}))?\)|#L?(\d{1,9})(?:-L?\d+)?|["']?[:,]?(?: on)? line (\d{1,9}))(?![\d-])/y;
// shortcut: 記号だらけの長い行では、後ろのほうのパスを見つけない。困ったら、確かめる数を減らす工夫をする
const [MOST, LONGEST] = [1000, 400];

const count = (text: string, char: string) => text.split(char).length - 1;

/** 文の終わりの記号と、対になっていない閉じかっこを除いた長さ。 */
function trimmed(text: string): string {
  let rest = text;
  for (;;) {
    const last = rest.at(-1) ?? '';
    const pair = { ')': '(', ']': '[', '}': '{' }[last];
    if (pair ? count(rest, last) <= count(rest, pair) : !/[.,;:!?]/.test(last)) return rest;
    rest = rest.slice(0, -1);
  }
}

export const isWeb = (target: string): boolean => /^https?:\/\//i.test(target);

export function findUrls(text: string): FoundLink[] {
  return [...text.matchAll(URL_TEXT)].map(({ 0: found, index }) => {
    const target = trimmed(found);
    return { start: index, end: index + target.length, target, at: [] };
  });
}

/** `from` から `to` までに掛かる、パスかもしれないもの。重なりうる。本当にあるかは、呼ぶ側が確かめる。 */
export function findPaths(text: string, from = 0, to = text.length): FoundLink[] {
  const urls = findUrls(text);
  const ends = Array.from(text.matchAll(ENDS), ({ index }) => index);
  const found: FoundLink[] = [];
  for (const { index: start } of text.matchAll(STARTS)) {
    if (start >= to || found.length > MOST) break;
    if (start + LONGEST < from) continue;
    while (ends[0] <= start) ends.shift();
    REACH.lastIndex = start;
    const reach = start + Math.min(REACH.exec(text)?.[0].length ?? 0, LONGEST);
    for (const end of ends) {
      if (end > reach) break;
      const target = text.slice(start, end);
      const words = target.split(/\s/);
      // フォルダの区切りか拡張子のあるもの。前後に、記号だけの語が付いたものは除く
      if (!/\/|\.\w+$/.test(target) || ![words[0], words.at(-1)!].every((word) => /[\p{L}\p{N}]/u.test(word))) continue;
      PLACE.lastIndex = end;
      const place = PLACE.exec(text);
      const links = [{ start, end, target, at: [] as number[] }];
      if (place) links.push({ start, end: end + place[0].length, target, at: place.slice(1).filter(Boolean).map(Number) });
      found.push(...links.filter((link) => link.end > from && urls.every((url) => link.start >= url.end || link.end <= url.start)));
    }
  }
  return found;
}

/** Markdown のリンクの行き先を、開く相手（URL か、書かれたとおりのパス）と、行と桁（:12:3、#L12）に分ける。 */
export function targetOf(href: string): Pick<FoundLink, 'target' | 'at'> {
  if (/^https?:/i.test(href)) return { target: href, at: [] };
  const [, path = href, ...place] = /^(.+?)(?::(\d{1,9})(?::(\d{1,9}))?|\((\d{1,9})(?:,(\d{1,9}))?\))?(?:#(?:L(\d{1,9}))?.*)?$/.exec(href) ?? [];
  const at = place.filter(Boolean).map(Number);
  // file:// は、開く側が %20 などを戻す
  if (path.startsWith('file://')) return { target: path, at };
  try {
    return { target: decodeURIComponent(path), at };
  } catch {
    return { target: path, at };
  }
}

/** 重なるものは、長いほうだけを残す。同じ所なら、名前の長いほう（「12:30」までが名前のファイルを、12 の 30 行目とみなさない）。 */
export function longest(links: FoundLink[]): FoundLink[] {
  const kept: FoundLink[] = [];
  for (const link of links.toSorted((a, b) => b.end - b.start - (a.end - a.start) || b.target.length - a.target.length)) {
    if (kept.every((other) => link.end <= other.start || link.start >= other.end)) kept.push(link);
  }
  return kept;
}
