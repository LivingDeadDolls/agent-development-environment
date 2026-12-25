import { LanguageDescription } from '@codemirror/language';
import { languages } from '@codemirror/language-data';
import { classHighlighter, highlightTree } from '@lezer/highlight';

/** これより長いコードは、色分けしない（待つほうが困る） */
const MOST = 200_000;

/** 同じ色の、続いた文字。色を付けない所の kind は空 */
export interface Part {
  text: string;
  kind: string;
}

/** コードを、色ごとに分ける。知らない言語なら、全部が色の無い 1 つ。CodeText.svelte が、使うときに読み込む。 */
export async function paint(lang: string, text: string): Promise<Part[]> {
  const found = LanguageDescription.matchLanguageName(languages, lang) ?? LanguageDescription.matchFilename(languages, `x.${lang}`);
  if (!found || text.length > MOST) return [{ text, kind: '' }];
  const { language } = await found.load();
  const parts: Part[] = [];
  let at = 0;
  const add = (to: number, kind: string) => {
    if (to > at) parts.push({ text: text.slice(at, to), kind });
    at = to;
  };
  highlightTree(language.parser.parse(text), classHighlighter, (from, to, kind) => {
    add(from, '');
    add(to, kind);
  });
  add(text.length, '');
  return parts;
}
