import type { Block, Inline } from './markdown.ts';

/**
 * Markdown の中の HTML のうち、文書でよく使うものだけを、Markdown と同じ木にする。スクリプトや様式や、知らないものは捨てて、中の文字だけを残す。
 * 読むだけで、画面には入れない（DOMParser の作る文書では、スクリプトは動かず、画像も読まれない）。
 */
const parse = (html: string): HTMLElement => new DOMParser().parseFromString(html, 'text/html').body;
const DROPPED = /^(script|style|template|iframe|object|embed|svg|math|link|meta|title)$/;
const BLOCKS = /^(p|div|section|article|header|footer|main|center|h[1-6]|ul|ol|pre|blockquote|hr|details|table|figure)$/;
const nameOf = (node: Node): string => node.nodeName.toLowerCase();

function inlines(nodes: Iterable<Node>): Inline[] {
  return [...nodes].flatMap((node): Inline[] => {
    if (node.nodeType === 3) {
      const text = (node.textContent ?? '').replace(/\s+/g, ' ');
      return text ? [{ type: 'text', text }] : [];
    }
    if (node.nodeType !== 1 || DROPPED.test(nameOf(node))) return [];
    const element = node as Element;
    const of = () => inlines(element.childNodes);
    switch (nameOf(node)) {
      case 'br':
        return [{ type: 'break' }];
      case 'img':
        return [{ type: 'image', href: element.getAttribute('src') ?? '', text: element.getAttribute('alt') ?? '', width: Number.parseInt(element.getAttribute('width') ?? '', 10) || null }];
      case 'a':
        return element.getAttribute('href') ? [{ type: 'link', href: element.getAttribute('href')!, of: of() }] : of();
      case 'b':
      case 'strong':
        return [{ type: 'strong', of: of() }];
      case 'i':
      case 'em':
        return [{ type: 'em', of: of() }];
      case 's':
      case 'del':
        return [{ type: 'del', of: of() }];
      case 'code':
      case 'kbd':
        return [{ type: 'code', text: element.textContent ?? '' }];
      default:
        return of();
    }
  });
}

function blocks(parent: ParentNode): Block[] {
  const all: Block[] = [];
  /** 続けて並んだ文字や画像は、1 つの段落にする */
  let line: Node[] = [];
  const flush = () => {
    const of = inlines(line);
    if (of.some((one) => one.type !== 'text' || one.text.trim())) all.push({ type: 'paragraph', of });
    line = [];
  };
  for (const node of parent.childNodes) {
    const name = nameOf(node);
    if (node.nodeType !== 1 || !BLOCKS.test(name)) {
      line.push(node);
      continue;
    }
    flush();
    const element = node as Element;
    if (/^h\d$/.test(name)) all.push({ type: 'heading', depth: Number(name[1]), of: inlines(element.childNodes) });
    else if (name === 'hr') all.push({ type: 'rule' });
    else if (name === 'pre') all.push({ type: 'code', lang: '', text: element.textContent ?? '' });
    else if (name === 'blockquote') all.push({ type: 'quote', of: blocks(element) });
    else if (name === 'ul' || name === 'ol') {
      const items = [...element.children].filter((item) => nameOf(item) === 'li').map((item) => ({ checked: null, of: blocks(item) }));
      all.push({ type: 'list', ordered: name === 'ol', start: 1, items });
    } else if (name === 'table') {
      const [head = [], ...rows] = [...element.querySelectorAll('tr')].map((row) => [...row.children].map((cell) => inlines(cell.childNodes)));
      all.push({ type: 'table', align: head.map(() => null), head, rows });
    } else if (name === 'details') {
      const summary = element.querySelector('summary');
      const title = summary ? inlines(summary.childNodes) : [];
      summary?.remove();
      all.push({ type: 'fold', title, of: blocks(element) });
    } else all.push(...blocks(element));
  }
  flush();
  return all;
}

export const html = {
  blocks: (source: string): Block[] => blocks(parse(source)),
  // 文の中では、1 つのタグずつ届く（<b> と </b> は別々）。<br> と <img> のほかは、印を捨てて、中の文字だけを残す
  inline: (source: string): Inline[] => inlines(parse(source).childNodes),
};
