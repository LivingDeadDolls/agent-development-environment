import { LanguageDescription } from '@codemirror/language';
import { languages } from '@codemirror/language-data';
import { classHighlighter, highlightTree } from '@lezer/highlight';

/** これより長いコードは、色分けしない（待つほうが困る） */
const MOST = 200_000;

/** コードを、色ごとに分ける。知らない言語なら空。CodeText.svelte が、使うときに読み込む。 */
export async function paint(lang: string, text: string): Promise<{ text: string; kind: string }[]> {
  const found = LanguageDescription.matchLanguageName(languages, lang) ?? LanguageDescription.matchFilename(languages, `x.${lang}`);
  if (!found || text.length > MOST) return [];
  const { language } = await found.load();
  const parts: { text: string; kind: string }[] = [];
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
