import type { Terminal } from '@xterm/xterm';
import { pushedCells } from '../../domain/pushed-cells.ts';

const segmenter = new Intl.Segmenter();

/** 見た目の 1 文字ずつに分ける。 */
const letters = (text: string) =>
  Array.from(segmenter.segment(text), ({ segment }) => {
    const span = document.createElement('span');
    span.className = 'letter';
    span.textContent = segment;
    return span;
  });

/**
 * 変換中（IME）の表示を補う。xterm.js は、変換中の文字をカーソルの上に重ねるだけなので、右側の文字が隠れ、
 * どの文節を変換しているかも分からない。変換した文字を送るところには触らない。
 * shortcut: 右側の文字は WebGL の描画から写す。WebGL が使えないときは、xterm.js のまま隠れる
 */
export function installComposition(term: Terminal, signal: AbortSignal): void {
  const { textarea } = term;
  const screen = term.element?.querySelector<HTMLElement>('.xterm-screen');
  const view = screen?.querySelector<HTMLElement>('.composition-view');
  if (!textarea || !screen || !view) return;

  /** カーソルから右の写し。変換中の文字の右に置く */
  const tail = document.createElement('canvas');
  tail.className = 'composition-tail';
  tail.hidden = true;
  // 先に決めておく。使う前に、ほかが別の種類（webgl2）で開くと、2d では使えなくなる
  const context = tail.getContext('2d');
  view.after(tail);
  /** 写したますが空きか */
  let blanks: boolean[] = [];
  /** 入力欄の中で、変換が始まった位置。入力欄には、前に打った文字も残っている */
  let start = 0;
  let composing = false;
  let { cursorStyle } = term.options;

  const cell = () => ({ width: screen.clientWidth / term.cols, height: screen.clientHeight / term.rows });

  /** 下の端が、並べた文字の下の線（英字の足もと）に来る、大きさの無いもの */
  const foot = document.createElement('span');
  foot.style.display = 'inline-block';
  const ruler = new OffscreenCanvas(1, 1).getContext('2d')!;
  const core = (term as unknown as { _core: { unicodeService?: { getStringCellWidth(text: string): number }; _renderService?: { dimensions: { device: { char: { height: number; top: number } } } } } })._core;
  /** WebGL の描画が文字を置く、下の線の高さ（ますの上から）。文字の高さも下の線も、画素に丸めて決めているので、同じように求める。 */
  function baseline(): number | null {
    const char = core._renderService?.dimensions.device.char;
    if (!char) return null;
    const { fontSize = 0, fontFamily, fontWeight } = term.options;
    ruler.font = `${fontWeight} ${fontSize * devicePixelRatio}px ${fontFamily}`;
    ruler.textBaseline = 'ideographic';
    return (char.top + char.height - Math.abs(ruler.measureText('W').alphabeticBaseline)) / devicePixelRatio;
  }

  /** 変換中の文字を、今の文節に印を付けて出し直す。 */
  function mark(from = 0, to = 0) {
    const text = view!.textContent;
    const clause = document.createElement('span');
    clause.className = 'clause';
    clause.append(...letters(text.slice(from, to)));
    view!.replaceChildren(...letters(text.slice(0, from)), clause, ...letters(text.slice(to)));
    align();
  }

  /**
   * 字送りを、確定した後のます目に合わせる。ます目は画素に合わせて切り捨てた幅なので、文字の本来の幅で並べると、
   * 1 文字ごとに右へずれていく。縦も、確定した後と同じ高さ（baseline）にそろえる。
   * shortcut: ますの数は xterm.js の内部に聞く。聞けないときは、本来の幅のまま並ぶ
   */
  function align() {
    const { unicodeService } = core;
    if (!unicodeService) return;
    const { width } = cell();
    const spans = [...view!.querySelectorAll<HTMLElement>('.letter')];
    // 測り終えてから変える。交互にすると、1 文字ごとに配置の計算が走る
    const natural = spans.map((span) => span.getBoundingClientRect().width);
    view!.append(foot);
    const rise = foot.getBoundingClientRect().bottom - view!.getBoundingClientRect().top - (baseline() ?? NaN);
    foot.remove();
    spans.forEach((span, i) => Object.assign(span.style, { letterSpacing: `${unicodeService.getStringCellWidth(span.textContent) * width - natural[i]!}px`, bottom: `${rise || 0}px` }));
  }

  function place() {
    const { width } = cell();
    const left = view!.offsetLeft + view!.getBoundingClientRect().width;
    const shown = Math.min(pushedCells(blanks, Math.ceil(left / width) - term.buffer.active.cursorX) * width, screen!.clientWidth - left);
    tail.hidden = !composing || shown <= 0;
    tail.style.left = `${left}px`;
    tail.style.clipPath = `inset(0 calc(100% - ${shown}px) 0 0)`;
  }

  /** 描いた直後にだけ写せる（WebGL は、画面に出した後の絵を残さない）。 */
  function copy() {
    if (!composing) return;
    const source = screen!.querySelector<HTMLCanvasElement>(':scope > canvas:not(.xterm-link-layer)');
    const { cursorX, cursorY, baseY, viewportY } = term.buffer.active;
    const line = term.buffer.active.getLine(baseY + cursorY);
    const { width, height } = cell();
    blanks = [];
    if (source && line && context && baseY === viewportY && cursorX < term.cols) {
      const ratio = source.width / screen!.clientWidth;
      const [w, h] = [(term.cols - cursorX) * width, height];
      tail.width = Math.round(w * ratio);
      tail.height = Math.round(h * ratio);
      Object.assign(tail.style, { top: `${cursorY * height}px`, width: `${w}px`, height: `${h}px` });
      context.drawImage(source, Math.round(cursorX * width * ratio), Math.round(cursorY * height * ratio), tail.width, tail.height, 0, 0, tail.width, tail.height);
      for (let x = cursorX; x < term.cols; x++) {
        const found = line.getCell(x);
        // 幅 0 は、全角の文字の右半分
        blanks.push(!!found?.getWidth() && !found.getChars().trim());
      }
      // 色の付いた入力欄では、その色に合わせる。カーソルのますは塗られていることがあるので、同じ色の右隣から取る
      const here = line.getCell(cursorX);
      const next = cursorX + (here?.getWidth() || 1);
      const beside = line.getCell(next);
      const same = here?.isInverse() || (here?.getBgColorMode() === beside?.getBgColorMode() && here?.getBgColor() === beside?.getBgColor());
      const colored = same && beside && !beside.isBgDefault() && !beside.isInverse();
      const [r, g, b] = context.getImageData(Math.round((next - cursorX) * width * ratio) + 1, 1, 1, 1).data;
      view!.style.backgroundColor = colored ? `rgb(${r} ${g} ${b})` : '';
      // 0.299・0.587・0.114 は、色の明るさの重み
      view!.style.color = colored ? (0.299 * r + 0.587 * g + 0.114 * b < 128 ? 'white' : 'black') : '';
    }
    place();
  }

  const redraw = () => term.refresh(term.buffer.active.cursorY, term.buffer.active.cursorY);
  // どれも、xterm.js が受け取った後に届く（先に登録しているため）
  textarea.addEventListener(
    'compositionstart',
    () => {
      composing = true;
      // 塗りつぶしのカーソルは、右へずらした文字の先頭に重なって読みにくい
      cursorStyle = term.options.cursorStyle;
      term.options.cursorStyle = 'bar';
      start = textarea.selectionStart;
      redraw();
    },
    { signal },
  );
  textarea.addEventListener(
    'compositionupdate',
    () => {
      mark();
      place();
      redraw();
    },
    { signal },
  );
  textarea.addEventListener(
    'compositionend',
    () => {
      composing = false;
      term.options.cursorStyle = cursorStyle;
      tail.hidden = true;
    },
    { signal },
  );
  // WebKit は、今の文節を入力欄の選択範囲にしてから、これを送る。かなを打っている間は、幅の無い選択になる
  document.addEventListener(
    'selectionchange',
    () => {
      if (!composing || document.activeElement !== textarea) return;
      mark(Math.max(textarea.selectionStart - start, 0), Math.max(textarea.selectionEnd - start, 0));
      place();
    },
    { signal },
  );
  term.onRender(copy);
}
