import type { ChatFind } from '../../app/chat-find.svelte.ts';

/** 探す文字が出る所。数え方（domain/chat-find.ts の wordsOf）と、同じ並びになる */
const WORDS = '[data-words], .markdown :is(p, th, td, pre, summary)';
/** 印の名前（Find.svelte の ::highlight） */
const [ALL, NOW] = ['chat-found', 'chat-found-now'];
/** 今いる所の前後の、印を付ける数。とても多いときに、打つたびに待たせないように */
const AROUND = 300;

/** やり取り 1 つ（row）の中の、合った所。強調などで分かれた文字も、続けて見る。 */
function rangesIn(row: Element, pattern: RegExp): Range[] {
  const parts = row.matches(WORDS) ? [row] : [...row.querySelectorAll(WORDS)];
  return parts.flatMap((part) => {
    const walker = document.createTreeWalker(part, NodeFilter.SHOW_TEXT);
    const nodes: { node: Text; from: number }[] = [];
    let text = '';
    while (walker.nextNode()) {
      const node = walker.currentNode as Text;
      if (node.data) nodes.push({ node, from: text.length });
      text += node.data;
    }
    /** text の中の場所を、どの要素の何文字目かにする */
    const place = (offset: number, isEnd: boolean): [Text, number] => {
      const { node, from } = nodes.findLast(({ from }) => from < offset || (!isEnd && from === offset))!;
      return [node, offset - from];
    };
    return [...text.matchAll(pattern)].map(({ 0: { length }, index }) => {
      const range = new Range();
      range.setStart(...place(index, false));
      range.setEnd(...place(index + length, true));
      return range;
    });
  });
}

export function unmark(): void {
  // macOS 14.0 と 14.1 の WebKit には、まだ無い
  CSS.highlights?.delete(ALL);
  CSS.highlights?.delete(NOW);
}

/** 描いてあるものの、合った所に印を付ける。返すのは、今いる所。 */
export function mark(content: Element, { pattern, found, at, now }: ChatFind): Range | undefined {
  unmark();
  if (!pattern || !now) return undefined;
  const near = new Set(found.slice(Math.max(0, at - AROUND), at + AROUND).map(({ number }) => number));
  const all: Range[] = [];
  let current: Range | undefined;
  for (const row of content.querySelectorAll<HTMLElement>('[data-number]')) {
    const number = Number(row.dataset.number);
    if (!near.has(number)) continue;
    const ranges = rangesIn(row, pattern);
    all.push(...ranges);
    if (number === now.number) current = ranges[Math.min(now.place, ranges.length - 1)];
  }
  CSS.highlights?.set(ALL, new Highlight(...all));
  if (current) CSS.highlights?.set(NOW, new Highlight(current));
  return current;
}
