import { titleOf, type Item, type Numbered } from './chat.ts';
import { parseMarkdown, textsOf } from './markdown.ts';

/** 会話の中で、合った所 1 つ。place は、そのやり取りの中の何番目か（0 から） */
export interface Found {
  number: number;
  place: number;
}

/** 探す文字に合うもの。大文字と小文字は区別しない。空白だけなら null。 */
export const patternOf = (text: string): RegExp | null => (text.trim() ? new RegExp(text.replace(/[.*+?^${}()|[\]\\]/g, '\\$&'), 'gi') : null);

/** 画面に出る文字を、まとまりごとに、描く順で。合う所の数は、これで数える（印は、描いたものに付ける）。入るものは、Rust の側（crates/chat/src/find.rs の words）とそろえる。 */
export function wordsOf(item: Item): string[] {
  switch (item.type) {
    case 'user':
      return [item.text];
    case 'agent':
    case 'thought':
      return textsOf(parseMarkdown(item.text));
    case 'tool':
      return [titleOf(item.title)];
    case 'subagent':
      return [[item.title, item.detail].filter(Boolean).join(' — ')];
    case 'plan':
      return item.steps.map(({ text }) => text);
    case 'question':
      return [item.message];
    case 'notice':
      return [item.title, item.detail];
    case 'end':
      return [item.detail];
    default:
      return [];
  }
}

/** 合った所の全部。古い順。 */
export const foundIn = (items: Numbered[], pattern: RegExp): Found[] =>
  items.flatMap(({ number, item }) => wordsOf(item).flatMap((words) => [...words.matchAll(pattern)]).map((_, place) => ({ number, place })));
