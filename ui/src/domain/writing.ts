/** 指示を書くときの手助け。送るのは、打った文字のまま。 */

/** これより長い文では、目立たせない（打つたびに、全部を見るため） */
const MOST = 20_000;
/** コードのまとまり・コード・ファイルの指し方・先頭のコマンド */
const MARKED = /```[^\n]*\n[\s\S]*?(?:```|$)|`[^`\n]+`|(?<![\w.%+/-])@(?:"[^"\n]+"|[^\s"@()、。，．「」（）]+)|^\/\S+/g;

/** 目立たせる所と、そうでない所に分ける。無ければ空。 */
export function piecesOf(text: string): { text: string; marked: boolean }[] {
  const found = text.length > MOST ? [] : [...text.matchAll(MARKED)];
  const pieces: { text: string; marked: boolean }[] = [];
  let at = 0;
  for (const { 0: part, index } of found) {
    if (index > at) pieces.push({ text: text.slice(at, index), marked: false });
    pieces.push({ text: part, marked: true });
    at = index + part.length;
  }
  if (found.length && at < text.length) pieces.push({ text: text.slice(at), marked: false });
  return pieces;
}

/** 行の頭の、箇条書き・番号・引用の印 */
const HEAD = /^(\s*)(?:([-*+])|(\d{1,9})([.)])|(>))(\s+)(.*)$/;

/** 改行したときに、次の行の頭に入れるもの（箇条書きの続きなど）。印だけの行なら、続けるのをやめて、その印を消す（erase は、消す文字数）。 */
export function nextLine(text: string, caret: number): { insert: string; erase: number } {
  const line = text.slice(text.lastIndexOf('\n', caret - 1) + 1, caret);
  const [, indent = '', bullet, number, close, quote, space, rest] = HEAD.exec(line) ?? [];
  if (space === undefined) return { insert: `\n${/^\s*/.exec(line)![0]}`, erase: 0 };
  if (!rest.trim()) return { insert: '', erase: line.length };
  return { insert: `\n${indent}${bullet ?? quote ?? `${Number(number) + 1}${close}`}${space}`, erase: 0 };
}
