/**
 * 行の途中に `by` ます分の文字が入るとき、一緒に右へ動かすますの数。blanks は、カーソルから右の、それぞれのますが空きか。
 * 広く空いた先にあるもの（右端の時刻や、入力欄の枠など）は、押さずに済む間は動かさない。
 */
export function pushedCells(blanks: boolean[], by: number): number {
  let end = 0;
  for (;;) {
    let next = end;
    while (next < blanks.length && blanks[next]) next++;
    if (next === blanks.length) return end;
    const gap = next - end;
    if (gap >= 2 && gap > by) return end;
    end = next;
    while (end < blanks.length && !blanks[end]) end++;
  }
}
