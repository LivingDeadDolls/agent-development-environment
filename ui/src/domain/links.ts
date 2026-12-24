/** 文字列の中のリンク。start と end は、文字列の中の位置（end は含まない） */
export interface FoundLink {
  start: number;
  end: number;
  /** 開く相手。URL か、書かれたとおりのパス（行番号は除く） */
  target: string;
}

/** ホストとポートは、日本語などの文字の手前で終わる（「http://localhost:5173を開く」のように、空白なしで文が続く）。パスには入ってよい */
const URL_TEXT = /https?:\/\/[^\s"'`<>|\\^{}/\u0080-\uffff]+(?:\/[^\s"'`<>|\\^{}、。，．「」『』（）【】]*)?/gi;
/** パスに見える並び。広いほうは [id] や (group) の付いたフォルダも含み、狭いほうは、かっこや日本語で囲まれたものを取り出す */
const PATH_TEXTS = [/[^\s"'`<>|、。「」『』（）【】]+/g, /[\w./~@%+=:,-]+/g];
/** 後ろの行番号（:12、:12:3、(12,3)） */
const PLACE = /(?::\d+){1,2}$|\(\d+(?:,\d+)?\)$/;
const OPENING = /^[([{]+/;
const CLOSING = /[)\]},.;:!?]+$/;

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

export function findUrls(text: string): FoundLink[] {
  return [...text.matchAll(URL_TEXT)].map(({ 0: found, index }) => {
    const target = trimmed(found);
    return { start: index, end: index + target.length, target };
  });
}

/** パスかもしれないもの。重なりうる。本当にあるかは、呼ぶ側が確かめる。 */
export function findPaths(text: string): FoundLink[] {
  const urls = findUrls(text);
  const found = new Map<string, FoundLink>();
  for (const pattern of PATH_TEXTS) {
    for (const { 0: token, index } of text.matchAll(pattern)) {
      const open = token.match(OPENING)?.[0].length ?? 0;
      // 対になっているかっこはフォルダの名前かもしれないので、そのままと、前後のかっこを除いたものの両方
      for (const [skip, raw] of [
        [0, token],
        [0, token.replace(CLOSING, '')],
        [open, token.slice(open).replace(CLOSING, '')],
        [open, token.slice(open).replace(/[.,;:!?]+$/, '')],
      ] as const) {
        const target = raw.replace(PLACE, '');
        const [start, end] = [index + skip, index + skip + raw.length];
        // フォルダの区切りか拡張子のあるもの
        if (!/[^./~]/.test(target) || !/\/|\.\w+$/.test(target)) continue;
        if (urls.some((url) => start < url.end && end > url.start)) continue;
        found.set(`${start}:${end}`, { start, end, target });
      }
    }
  }
  return [...found.values()];
}

/** Markdown のリンクの行き先を、開く相手（URL か、書かれたとおりのパス）にする。行番号（:12、#L12）は除く。 */
export function targetOf(href: string): string {
  if (/^https?:/i.test(href)) return href;
  const path = href.replace(/#.*$/, '').replace(PLACE, '') || href;
  // file:// は、開く側が %20 などを戻す
  if (path.startsWith('file://')) return path;
  try {
    return decodeURIComponent(path);
  } catch {
    return path;
  }
}

/** 重なるものは、長いほうだけを残す。 */
export function longest(links: FoundLink[]): FoundLink[] {
  const kept: FoundLink[] = [];
  for (const link of links.toSorted((a, b) => b.end - b.start - (a.end - a.start))) {
    if (kept.every((other) => link.end <= other.start || link.start >= other.end)) kept.push(link);
  }
  return kept;
}
