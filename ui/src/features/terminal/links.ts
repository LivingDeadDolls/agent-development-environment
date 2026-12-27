import type { IBufferRange, ILink, Terminal } from '@xterm/xterm';
import { single } from '../../components/clicks.ts';
import { findPaths, findUrls, longest, type FoundLink } from '../../domain/links.ts';

/** リンクを扱う側。 */
export interface LinkActions {
  /** 書かれたもののうち、本当にあるファイルかフォルダ */
  findFiles(texts: string[]): Promise<boolean[]>;
  /** at は、パスに付いていた行と桁。other は、設定した所でない、もう一方で開く（⇧ を押しながら） */
  open(link: string, at: number[], other: boolean): void;
  /** ⌘ を押さずに、クリックした。x と y は、画面の中の場所 */
  onClick(link: string, x: number, y: number): void;
  /** リンクに乗せた・離れた（null） */
  onHover(link: string | null): void;
}

/** 折り返した行を、これだけまではつなげて読む（1 行が何万文字もある出力で、遅くならないように） */
const ROWS = 20;

/** 折り返しをつないだ 1 行と、それぞれの文字（UTF-16 の 1 単位ごと）のある所。 */
function readLine(term: Terminal, y: number) {
  const buffer = term.buffer.active;
  let first = y;
  while (first > 1 && y - first < ROWS && buffer.getLine(first - 1)?.isWrapped) first--;
  let text = '';
  /** 1 から数えた、文字の左端と右端 */
  const cells: { y: number; left: number; right: number }[] = [];
  for (let row = first; row - y < ROWS; row++) {
    const line = buffer.getLine(row - 1);
    if (!line || (row > first && !line.isWrapped)) break;
    for (let x = 0; x < line.length; x++) {
      const cell = line.getCell(x);
      // 全角の文字の右半分
      if (!cell?.getWidth()) continue;
      // 全角の文字が収まらずに空いた、右端の 1 ます（空白として読むと、日本語の入ったパスや URL がそこで切れる）
      if (!cell.getChars() && x === line.length - 1 && buffer.getLine(row)?.isWrapped && buffer.getLine(row)?.getCell(0)?.getWidth() === 2) continue;
      const chars = cell.getChars() || ' ';
      text += chars;
      for (let i = 0; i < chars.length; i++) cells.push({ y: row, left: x + 1, right: x + cell.getWidth() });
    }
  }
  return { text, cells };
}

/** 出力の中の URL とファイルのパスを、⌘ を押しながらのクリックで開けるようにする。 */
export function installLinks(term: Terminal, { findFiles, open, onClick, onHover }: LinkActions): void {
  const openOnce = single(open);
  const activate = (event: MouseEvent, link: string, at: number[] = []) => {
    if (event.metaKey) openOnce(event, link, at, event.shiftKey);
    else if (event.button === 0 && !term.hasSelection()) onClick(link, event.clientX, event.clientY);
  };
  let leaving = 0;
  const hover = (_: MouseEvent, link: string) => {
    clearTimeout(leaving);
    onHover(link);
  };
  // 近くの行が描き直されるたびに、離れてすぐ乗り直したことになる。すぐに消すと、行き先がちらつく
  const leave = () => {
    clearTimeout(leaving);
    leaving = window.setTimeout(onHover, 150, null);
  };
  // 出力が付けたリンク（OSC 8）。見えている文字と行き先が違うことがあるので、乗せたときに行き先を見せる
  term.options.linkHandler = { activate: (event, link) => activate(event, link), hover, leave, allowNonHttpProtocols: true };
  term.registerLinkProvider({
    async provideLinks(y, callback) {
      const { text, cells } = readLine(term, y);
      const here = (cell: { y: number }) => cell.y === y;
      const urls = findUrls(text);
      const paths = findPaths(text, cells.findIndex(here), cells.findLastIndex(here) + 1, urls);
      const there = paths.length ? await findFiles(paths.map(({ target }) => target)).catch(() => []) : [];
      const links = [...urls, ...longest(paths.filter((_, i) => there[i]))].map(({ start, end, target, at }: FoundLink): ILink => {
        const [from, to] = [cells[start], cells[end - 1]];
        const range: IBufferRange = { start: { x: from.left, y: from.y }, end: { x: to.right, y: to.y } };
        return { range, text: [target, ...at].join(':'), activate: (event) => activate(event, target, at), hover, leave };
      });
      callback(links.filter(({ range }) => range.start.y <= y && range.end.y >= y));
    },
  });
}
