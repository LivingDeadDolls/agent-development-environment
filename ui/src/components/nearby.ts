/** 見える所の、これだけ手前（px）から用意しておく */
const MARGIN = 800;

/** 要素が、スクロールする枠の見える所の近くに来たか・離れたかを知らせるもの。返した口で外す。 */
export type Nearby = (el: Element, tell: (near: boolean) => void) => () => void;

/** around は、知らせる前後に、することがあるとき（`holdPlace` の during など）。 */
export function nearbyIn(box: HTMLElement, around: (tell: () => void) => void = (tell) => tell()): { nearby: Nearby; stop: () => void } {
  const told = new Map<Element, (near: boolean) => void>();
  const observer = new IntersectionObserver((entries) => around(() => entries.forEach(({ target, isIntersecting }) => told.get(target)?.(isIntersecting))), { root: box, rootMargin: `${MARGIN}px 0px` });
  return {
    nearby: (el, tell) => {
      told.set(el, tell);
      observer.observe(el);
      return () => {
        told.delete(el);
        observer.unobserve(el);
      };
    },
    stop: () => observer.disconnect(),
  };
}

/**
 * 上のほうの高さが変わっても、見ている所を動かさない（WebKit には、この仕組みが無い）。
 * 見ている所の目印は、data-hold の付いた要素のうち、一番上に見えているもの。below は、枠の上に重なって止まっている見出しの高さ（px）。
 * free は、ほかの所が送る場所を決めているので、手を出さない間（一番下に付いていくなど）。
 * grows なら、上の端に掛かっているものは、描かれると仮の高さから下へ伸びる（content-visibility）。その次のものを目印にする。
 * during は、act で変わる高さを、その場で合わせる。後に回すと、先に「送った」知らせが届いたときに、ずれた所を覚えてしまう。
 */
export function holdPlace(box: HTMLElement, content: HTMLElement, below: number, { free = () => false, grows = false }: { free?: () => boolean; grows?: boolean } = {}): { during: (act: () => void) => void; stop: () => void } {
  let mark: { el: Element; top: number } | null = null;
  const remember = () => {
    const { left, top, width, bottom } = box.getBoundingClientRect();
    // 上に重なっているもの（検索欄など）の下を見る
    let el = document.elementsFromPoint(left + width / 2, top + below + 2).find((one) => one !== box && box.contains(one))?.closest('[data-hold]');
    const next = grows && el?.nextElementSibling;
    if (next && el!.getBoundingClientRect().top < top && next.getBoundingClientRect().top < bottom) el = next;
    mark = el ? { el, top: el.getBoundingClientRect().top } : null;
  };
  const hold = () => {
    if (!mark?.el.isConnected) return remember();
    if (free()) return;
    const moved = mark.el.getBoundingClientRect().top - mark.top;
    if (moved) box.scrollTop += moved;
  };
  const observer = new ResizeObserver(hold);
  observer.observe(content);
  box.addEventListener('scroll', remember, { passive: true });
  return {
    during(act) {
      remember();
      act();
      hold();
    },
    stop() {
      observer.disconnect();
      box.removeEventListener('scroll', remember);
    },
  };
}
