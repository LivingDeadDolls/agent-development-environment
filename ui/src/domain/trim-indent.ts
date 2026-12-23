/** 行にそろって付いている、行頭の空白を除く。column は、1 行目を選び始めた桁（行の途中から選ぶと、1 行目だけ空白が欠けている）。 */
export function trimIndent(text: string, column: number): string {
  const lines = text.split('\n');
  const missing = (i: number) => (i ? 0 : column);
  const indents = lines.flatMap((line, i) => (line.trim() ? [line.search(/[^ ]/) + missing(i)] : []));
  const indent = Math.min(...indents);
  return lines.map((line, i) => (line.trim() ? line.slice(Math.max(0, indent - missing(i))) : '')).join('\n');
}
