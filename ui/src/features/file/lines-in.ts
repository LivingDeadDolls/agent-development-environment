/** 見た目（Markdown のプレビュー）で選んでいる所の、元の文字（text）での行（1 から。両端を含む）。段落の単位で決まる。そこで選んでいなければ undefined。 */
export function linesIn(content: HTMLElement | undefined, text: string): [from: number, to: number] | undefined {
  const selection = document.getSelection();
  if (!content || !selection || selection.isCollapsed) return undefined;
  const { startContainer, endContainer } = selection.getRangeAt(0);
  const blocks = [...content.querySelectorAll<HTMLElement>('[data-line]')];
  const at = (node: Node) => blocks.findIndex((block) => block.contains(node));
  const [first, last] = [at(startContainer), at(endContainer)];
  if (first < 0) return undefined;
  const line = (i: number) => Number(blocks[i]?.dataset.line);
  const lines = text.split('\n');
  // 次の段落の前か、終わりまで。後ろの空いた行は、入れない
  let to = (line(Math.max(first, last) + 1) || lines.length + 1) - 1;
  while (to > line(first) && !lines[to - 1]?.trim()) to--;
  return [line(first), to];
}
