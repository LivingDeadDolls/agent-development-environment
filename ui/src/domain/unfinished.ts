import { marked } from 'marked';

/** 印だけが届いた行。見出し・一覧（チェック付きも）・引用・表・区切り線・コードブロックの始まりで、続きが届くまで、どれになるか決まらない */
const MARKS_ONLY = /^[>\s]*(?:[-*+_=>|#`~\s]+|(?:[-*+]|\d{1,9}[.)])\s+\[[ xX]?\]?\s*|\d{1,9}[.)]?\s*|`{3,}[^`]*|~{3,}.*)$/;
/** 終わりにある、文の中の印の途中。\ と & は、続く文字と合わせて 1 文字になる */
const LOOSE_END = /(?:&[#\w]{0,8}|[*_~`\\![]+)$/;

/** 最後のコードブロックを閉じた所の、すぐ後（無ければ 0）。閉じていないコードブロックの中で終わっていれば null */
function afterCode(text: string): number | null {
  let [fence, end] = ['', 0];
  // 一覧の中では字下げされ、引用の中では > が付く
  for (const { 0: line, 1: marks, 2: rest, index } of text.matchAll(/^[ \t>]*(`{3,}|~{3,})([^\n]*)$/gm)) {
    if (!fence) fence = marks!;
    else if (marks![0] === fence[0] && marks!.length >= fence.length && !rest!.trim()) [fence, end] = ['', index + line.length];
  }
  return fence ? null : end;
}

const count = (text: string, pattern: RegExp) => text.match(pattern)?.length ?? 0;

/** 最後の段落の、閉じていない強調・コード・リンクを閉じる。code は、最後のコードブロックの後。 */
function closed(text: string, code: number): string {
  const start = Math.max(code, text.lastIndexOf('\n\n') + 1);
  const [before, own] = [text.slice(0, start), text.slice(start)];
  /** コードの中の印を数えないように、同じ長さの文字に置き換えたもの */
  const plain = own.replace(/(`+)(?!`)[^]*?[^`]\1(?!`)/g, (code) => 'x'.repeat(code.length));
  const open = plain.indexOf('`');
  if (open >= 0) {
    const marks = /^`+/.exec(plain.slice(open))![0];
    if (own.slice(open + marks.length).trim()) return `${before}${own}${marks}`;
  }
  const end = plain.trimEnd().replace(LOOSE_END, '').trimEnd().length;
  // 行き先の途中のリンクは、文字だけを先に見せる。画像は、全部が届いてから。a[0] のような、英数字に続くものは、リンクではない
  const link = /(!?)(?<![\w)\]]!?)\[([^[\]\n]*)(?:\](?:\([^()\n]*)?)?$/.exec(plain.slice(0, end));
  const words = link ? [link.index + 1, link.index + 1 + (link[1] ? 0 : link[2]!.length)] : [end, end];
  const shown = own.slice(0, link?.index ?? end) + own.slice(...words);
  const outside = plain.slice(0, link?.index ?? end) + plain.slice(...words);
  const ends = [
    [count(outside, /(?<![*\\\s])\*(?!\*)|(?<![*\\])\*(?![*\s])/g), '*'],
    [count(outside, /(?<!\\)\*\*/g), '**'],
    [count(outside, /(?<!\\)~~/g), '~~'],
  ] as const;
  return before + shown + ends.filter(([count]) => count % 2).map(([, mark]) => mark).join('');
}

/**
 * 書かれている途中の Markdown の、まだ何になるか決まらない終わりを、除くか、閉じた形にする。
 * そのまま読むと、1 文字届くたびに、段落が見出しや表に変わったり、見えていた文字が消えたりして、画面ががたつく。
 * 書き終わったものには使わない（書かれたとおりに見せる）。
 */
export function steady(text: string): string {
  const start = text.lastIndexOf('\n') + 1;
  const [before, last] = [text.slice(0, start), text.slice(start)];
  const code = afterCode(before);
  if (code === null) return /^[ \t>]*[`~]+$/.test(last) ? before : text;
  const rest = MARKS_ONLY.test(last) ? before : text;
  // 表は、見出しの下の線までが届いて、初めて表になる
  const table = /(?:^|\n)((?:[ \t]*\|[^\n]*(?:\n|$))+)$/.exec(rest)?.[1];
  if (table && table.trimEnd().split('\n').length <= 2 && marked.lexer(table)[0]?.type !== 'table') return rest.slice(0, -table.length);
  return closed(rest, code);
}
