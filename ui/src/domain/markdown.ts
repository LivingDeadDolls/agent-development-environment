import { Marked, marked, type Token, type Tokens } from 'marked';

/** 文の中のもの。 */
export type Inline =
  | { type: 'text'; text: string }
  | { type: 'code'; text: string }
  | { type: 'strong' | 'em' | 'del'; of: Inline[] }
  | { type: 'link'; href: string; of: Inline[] }
  /** 自分のファイルを読むとき（parseFile）だけ */
  | { type: 'image'; href: string; text: string; width: number | null }
  | { type: 'math'; text: string }
  | { type: 'break' };

/** 段落など。 */
export type Block =
  | { type: 'paragraph'; of: Inline[] }
  | { type: 'heading'; depth: number; of: Inline[] }
  | { type: 'code'; lang: string; text: string }
  | { type: 'quote'; of: Block[] }
  | { type: 'list'; ordered: boolean; start: number; items: ListItem[] }
  | { type: 'table'; align: Align[]; head: Inline[][]; rows: Inline[][][] }
  | { type: 'rule' }
  /** 折りたたみ（<details>）と、数式（TeX）。parseFile だけ */
  | { type: 'fold'; title: Inline[]; of: Block[] }
  | { type: 'math'; text: string };

export interface ListItem {
  /** チェックリストでなければ null */
  checked: boolean | null;
  of: Block[];
}

export type Align = 'left' | 'center' | 'right' | null;

const NAMED: Record<string, string> = { amp: '&', lt: '<', gt: '>', quot: '"', apos: "'", nbsp: '\u00a0' };

/** 中に入っているもの。無い種類もある */
const inside = (token: Token): Token[] | undefined => ('tokens' in token ? token.tokens : undefined);

/**
 * 見えない文字と、並びを逆にする文字を除く。届いたものからは core が除いているが、文字参照（&#x202e; など）で書くと、また入る。
 * 字をつなぐ U+200C と U+200D は、絵文字などに要るので残す。
 */
const visible = (text: string): string => text.replace(/[\p{Cf}\p{Cc}]/gu, (char) => (/[\n\t\u200c\u200d]/.test(char) ? char : ''));

/** 文字参照（&amp; など）を、文字にする。marked は、HTML に入れる前提で、残したまま返すことがある。 */
const decoded = (text: string): string =>
  visible(text.replace(/&(?:#(\d{1,7})|#x([\da-f]{1,6})|([a-z]+));/gi, (whole, decimal, hex, name) => {
    if (name) return NAMED[name] ?? whole;
    const code = decimal ? parseInt(decimal, 10) : parseInt(hex, 16);
    return code > 0 && code <= 0x10ffff ? String.fromCodePoint(code) : whole;
  }));

/** 中に書かれた HTML の読み方。無ければ、書いたままの文字にする */
type Html = { blocks: (html: string) => Block[]; inline: (html: string) => Inline[] } | null;

function inline(tokens: Token[] = [], html: Html = null): Inline[] {
  return tokens.flatMap((token): Inline[] => {
    const { type } = token;
    const of = inside(token);
    if (type === 'strong' || type === 'em' || type === 'del') return [{ type, of: inline(of, html) }];
    if (type === 'codespan') return [{ type: 'code', text: (token as Tokens.Codespan).text }];
    if (type === 'br') return [{ type: 'break' }];
    if (type === 'math') return [{ type, text: (token as Tokens.Generic).text }];
    if (type === 'link') return [{ type: 'link', href: decoded((token as Tokens.Link).href), of: inline(of, html) }];
    // 外の画像は読みに行かない（読むだけで、書かれた URL に中身が伝わることがある）。リンクにする
    if (type === 'image') {
      const { text, ...image } = token as Tokens.Image;
      const href = decoded(image.href);
      if (html) return [{ type: 'image', href, text: decoded(text), width: null }];
      return [{ type: 'link', href, of: [{ type: 'text', text: decoded(text) || href }] }];
    }
    // HTML は、書いたままの文字にする
    if (type === 'html') return html ? html.inline(token.raw) : [{ type: 'text', text: token.raw }];
    if (of?.length) return inline(of, html);
    return [{ type: 'text', text: decoded((token as Tokens.Text).text ?? token.raw) }];
  });
}

function blocks(tokens: Token[], html: Html = null): Block[] {
  return tokens.flatMap((token): Block[] => {
    const of = inside(token);
    switch (token.type) {
      case 'space':
      case 'def':
      case 'checkbox':
        return [];
      case 'heading':
        return [{ type: 'heading', depth: (token as Tokens.Heading).depth, of: inline(of, html) }];
      case 'code': {
        const { lang, text } = token as Tokens.Code;
        if (html && lang === 'math') return [{ type: 'math', text }];
        return [{ type: 'code', lang: lang?.trim().split(/\s/)[0] ?? '', text }];
      }
      case 'blockquote':
        return [{ type: 'quote', of: blocks(of ?? [], html) }];
      case 'list': {
        const { ordered, start, items } = token as Tokens.List;
        return [{ type: 'list', ordered, start: Number(start) || 1, items: items.map((item) => ({ checked: item.task ? !!item.checked : null, of: blocks(item.tokens, html) })) }];
      }
      case 'table': {
        const { align, header, rows } = token as Tokens.Table;
        const cells = (row: Tokens.TableCell[]) => row.map((cell) => inline(cell.tokens, html));
        return [{ type: 'table', align, head: cells(header), rows: rows.map(cells) }];
      }
      case 'math':
        return [{ type: 'math', text: (token as Tokens.Generic).text }];
      case 'hr':
        return [{ type: 'rule' }];
      case 'html':
        return html ? html.blocks(token.raw) : [{ type: 'paragraph', of: [{ type: 'text', text: token.raw.trimEnd() }] }];
      default:
        return [{ type: 'paragraph', of: of?.length ? inline(of, html) : [{ type: 'text', text: decoded(token.raw) }] }];
    }
  });
}

/**
 * Markdown を、描くための木にする。HTML は作らない（外から来た文字なので、中に書かれた HTML も動かさない）。
 * 1 つの改行も、改行として扱う。日本語の文では、空白に変わると、間が空いて見える。
 */
export const parseMarkdown = (text: string): Block[] => blocks(marked.lexer(text, { gfm: true, breaks: true }));

/** 数式の無い文書を読むもの。数式を探すと、長い文書では時間がかかる */
const plain = new Marked({ gfm: true });

/** 数式（$…$ と、行を分けた $$…$$）も読むもの。値段（$5 と $10）と、変数（$HOME と $PATH）は、数式としない。 */
const withMath = new Marked({
  gfm: true,
  extensions: [
    {
      name: 'math',
      level: 'block',
      start: (source) => /^\$\$/m.exec(source)?.index,
      tokenizer(source) {
        const found = /^\$\$([\s\S]+?)\$\$[ \t]*(?:\n|$)/.exec(source);
        return found ? { type: 'math', raw: found[0], text: found[1].trim() } : undefined;
      },
    },
    {
      name: 'math',
      level: 'inline',
      // US$ のように、英数字に続くものは、値段
      start: (source) => /(?<![A-Za-z0-9])\$/.exec(source)?.index,
      tokenizer(source) {
        const found = /^\$(?![\s$])((?:\\.|[^\\$\n])+?)(?<!\s)\$(?![A-Za-z0-9_])/.exec(source);
        return found ? { type: 'math', raw: found[0], text: found[1] } : undefined;
      },
    },
  ],
});

/** 自分のファイルを、見た目にするために読む。画像と、文書でよく使う HTML も読む（html。domain/markdown-html.ts）。line は、そのまとまりが始まる行（1 から）。 */
export function parseFile(text: string, html: NonNullable<Html>): { block: Block; line: number }[] {
  const all: { block: Block; line: number }[] = [];
  // 先頭の設定（front matter）は、見た目には出さない
  const front = /^---\n[\s\S]*?\n(?:---|\.\.\.)(?:\n|$)/.exec(text)?.[0] ?? '';
  let line = 1 + front.split('\n').length - 1;
  /** 開いたままの <details>。中は Markdown で書かれ、閉じるまでが別のまとまりとして届く */
  const open: Extract<Block, { type: 'fold' }>[] = [];
  for (const token of (text.includes('$') ? withMath : plain).lexer(text.slice(front.length))) {
    const starts = token.type === 'html' && /<details\b/i.test(token.raw) && !/<\/details>/i.test(token.raw);
    const ends = token.type === 'html' && /^\s*<\/details>/i.test(token.raw);
    const found = blocks([token], html);
    const parent = open.at(-1);
    if (ends) open.pop();
    else if (parent) parent.of.push(...found);
    else all.push(...found.map((block) => ({ block, line })));
    const fold = found.at(-1);
    if (starts && fold?.type === 'fold') open.push(fold);
    line += token.raw.split('\n').length - 1;
  }
  return all;
}
