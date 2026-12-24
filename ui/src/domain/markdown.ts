import { marked, type Token, type Tokens } from 'marked';

/** 文の中のもの。 */
export type Inline =
  | { type: 'text'; text: string }
  | { type: 'code'; text: string }
  | { type: 'strong' | 'em' | 'del'; of: Inline[] }
  | { type: 'link'; href: string; of: Inline[] }
  | { type: 'break' };

/** 段落など。 */
export type Block =
  | { type: 'paragraph'; of: Inline[] }
  | { type: 'heading'; depth: number; of: Inline[] }
  | { type: 'code'; lang: string; text: string }
  | { type: 'quote'; of: Block[] }
  | { type: 'list'; ordered: boolean; start: number; items: ListItem[] }
  | { type: 'table'; align: Align[]; head: Inline[][]; rows: Inline[][][] }
  | { type: 'rule' };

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

function inline(tokens: Token[] = []): Inline[] {
  return tokens.flatMap((token): Inline[] => {
    const { type } = token;
    const of = inside(token);
    if (type === 'strong' || type === 'em' || type === 'del') return [{ type, of: inline(of) }];
    if (type === 'codespan') return [{ type: 'code', text: (token as Tokens.Codespan).text }];
    if (type === 'br') return [{ type: 'break' }];
    if (type === 'link') return [{ type: 'link', href: decoded((token as Tokens.Link).href), of: inline(of) }];
    // 外の画像は読みに行かない（読むだけで、書かれた URL に中身が伝わることがある）。リンクにする
    if (type === 'image') {
      const { text, ...image } = token as Tokens.Image;
      const href = decoded(image.href);
      return [{ type: 'link', href, of: [{ type: 'text', text: decoded(text) || href }] }];
    }
    // HTML は、書いたままの文字にする
    if (type === 'html') return [{ type: 'text', text: token.raw }];
    if (of?.length) return inline(of);
    return [{ type: 'text', text: decoded((token as Tokens.Text).text ?? token.raw) }];
  });
}

function blocks(tokens: Token[]): Block[] {
  return tokens.flatMap((token): Block[] => {
    const of = inside(token);
    switch (token.type) {
      case 'space':
      case 'def':
      case 'checkbox':
        return [];
      case 'heading':
        return [{ type: 'heading', depth: (token as Tokens.Heading).depth, of: inline(of) }];
      case 'code': {
        const { lang, text } = token as Tokens.Code;
        return [{ type: 'code', lang: lang?.trim().split(/\s/)[0] ?? '', text }];
      }
      case 'blockquote':
        return [{ type: 'quote', of: blocks(of ?? []) }];
      case 'list': {
        const { ordered, start, items } = token as Tokens.List;
        return [{ type: 'list', ordered, start: Number(start) || 1, items: items.map((item) => ({ checked: item.task ? !!item.checked : null, of: blocks(item.tokens) })) }];
      }
      case 'table': {
        const { align, header, rows } = token as Tokens.Table;
        const cells = (row: Tokens.TableCell[]) => row.map((cell) => inline(cell.tokens));
        return [{ type: 'table', align, head: cells(header), rows: rows.map(cells) }];
      }
      case 'hr':
        return [{ type: 'rule' }];
      case 'html':
        return [{ type: 'paragraph', of: [{ type: 'text', text: token.raw.trimEnd() }] }];
      default:
        return [{ type: 'paragraph', of: of?.length ? inline(of) : [{ type: 'text', text: decoded(token.raw) }] }];
    }
  });
}

/**
 * Markdown を、描くための木にする。HTML は作らない（外から来た文字なので、中に書かれた HTML も動かさない）。
 * 1 つの改行も、改行として扱う。日本語の文では、空白に変わると、間が空いて見える。
 */
export const parseMarkdown = (text: string): Block[] => blocks(marked.lexer(text, { gfm: true, breaks: true }));
