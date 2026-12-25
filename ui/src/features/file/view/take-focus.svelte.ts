/**
 * ペインを使い始めたら、キーボードを受け取る。部品を作るときに呼ぶ。
 * 開いたばかりのときは、ほかの所（ファイルの一覧や検索の欄）で打っていれば、奪わない。
 */
export function takeFocus(focused: () => boolean, element: () => HTMLElement | null | undefined): void {
  let opened = false;
  $effect(() => {
    const [on, to] = [focused(), element()];
    if (!to) return;
    const at = document.activeElement;
    const free = at === document.body || !!to.closest('section')?.contains(at);
    if (on && !to.contains(at) && (opened || free)) to.focus();
    opened = true;
  });
}
