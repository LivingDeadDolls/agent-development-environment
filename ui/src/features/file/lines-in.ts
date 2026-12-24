/** 見た目（Markdown のプレビュー）で選んでいる所の、元の行（1 から。両端を含む）。段落の単位で決まる。選んでいなければ undefined。 */
export function linesIn(content: HTMLElement | undefined): [from: number, to: number] | undefined {
  const selection = document.getSelection();
  if (!content || !selection || selection.isCollapsed) return undefined;
  const { startContainer, endContainer } = selection.getRangeAt(0);
  const blocks = [...content.querySelectorAll<HTMLElement>('[data-line]')];
  const at = (node: Node) => blocks.findIndex((block) => block.contains(node));
  const [first, last] = [at(startContainer), at(endContainer)];
  if (first < 0) return undefined;
  const line = (i: number) => Number(blocks[i]?.dataset.line);
  // 次の段落の前まで。間の空いた行も入る
  const end = line(Math.max(first, last) + 1);
  return [line(first), Math.max(line(first), (end || line(Math.max(first, last)) + 1) - 1)];
}
