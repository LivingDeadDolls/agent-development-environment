/** 見出しか、関数や型などの名前 1 つ */
export interface OutlineItem {
  name: string;
  /** 深さ（1 から）。深いものは、前にある浅いものの中に入る */
  level: number;
  line: number;
  column: number;
  /** 関数・型・値。見出しなら null */
  kind: 'function' | 'type' | 'value' | null;
}

/** Markdown の見出しの一覧。コードの中の # は、見出しではない。 */
export function headingsOf(text: string): OutlineItem[] {
  const items: OutlineItem[] = [];
  /** 開いているコードの囲み */
  let fence: string | null = null;
  const lines = text.split('\n');
  // 先頭の設定（front matter）は飛ばす
  const start = lines[0] === '---' ? lines.findIndex((line, i) => i > 0 && /^(---|\.\.\.)\s*$/.test(line)) + 1 : 0;
  for (let i = start; i < lines.length; i++) {
    const mark = /^ {0,3}(`{3,}|~{3,})/.exec(lines[i])?.[1];
    if (mark) {
      if (!fence) fence = mark;
      else if (mark[0] === fence[0] && mark.length >= fence.length) fence = null;
      continue;
    }
    const found = fence ? null : /^ {0,3}(#{1,6})\s+(.*?)\s*#*\s*$/.exec(lines[i]);
    // 強調やリンクの印は、出さない
    const name = found?.[2].replace(/!?\[([^\]]*)\]\([^)]*\)/g, '$1').replace(/[*_`~]+/g, '').trim();
    if (found && name) items.push({ name, level: found[1].length, line: i + 1, column: 1, kind: null });
  }
  return items;
}

/** 名前の並びに、字下げから深さを付ける。 */
export function leveled(symbols: Omit<OutlineItem, 'level'>[]): OutlineItem[] {
  const above: number[] = [];
  return symbols.map((symbol) => {
    while (above.length && above.at(-1)! >= symbol.column) above.pop();
    above.push(symbol.column);
    return { ...symbol, level: above.length };
  });
}

/** 見えるもの。closed は、閉じているもの（行の番号）。parent は、中に入っているものがあるか。 */
export function shownItems(items: OutlineItem[], closed: ReadonlySet<number>): (OutlineItem & { parent: boolean })[] {
  const shown: (OutlineItem & { parent: boolean })[] = [];
  /** 閉じているものの深さ。これより深いものは、出さない */
  let hidden = Infinity;
  items.forEach((item, i) => {
    if (item.level > hidden) return;
    hidden = closed.has(item.line) ? item.level : Infinity;
    shown.push({ ...item, parent: (items[i + 1]?.level ?? 0) > item.level });
  });
  return shown;
}
