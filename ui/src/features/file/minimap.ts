import type { Extension } from '@codemirror/state';
import { EditorView, ViewPlugin } from '@codemirror/view';

const SVG = 'http://www.w3.org/2000/svg';
/** 幅と、1 行の高さ（画素）。1 文字は 1 画素で、幅に入らない分は描かない */
const [WIDTH, LINE] = [90, 3];

/** 右の端に出す、全体の形。押すとそこへ動き、見えている所を引くと、一緒に動く。描くのは出ている行だけなので、長いファイルでも重くならない。 */
class Minimap {
  readonly #view: EditorView;
  readonly #box = document.createElement('div');
  /** 見えている所 */
  readonly #frame = document.createElement('div');
  readonly #shape = document.createElementNS(SVG, 'path');
  /** 描いた初めの行（0 から） */
  #first = 0;

  constructor(view: EditorView) {
    this.#view = view;
    const [box, frame, svg] = [this.#box, this.#frame, document.createElementNS(SVG, 'svg')];
    box.className = 'cm-minimap';
    box.ariaHidden = 'true';
    svg.append(this.#shape);
    box.append(svg, frame);
    view.dom.append(box);
    view.scrollDOM.addEventListener('scroll', this.update);
    // エディターから、キーボードを外さない
    box.onmousedown = (event) => event.preventDefault();
    let held = { y: 0, top: 0 };
    box.onpointerdown = ({ button, clientY, pointerId, target }) => {
      if (button) return;
      box.setPointerCapture(pointerId);
      const { scrollDOM } = view;
      const { doc } = view.state;
      if (target !== frame) {
        const line = this.#first + 1 + Math.floor((clientY - box.getBoundingClientRect().top) / LINE);
        scrollDOM.scrollTop = view.lineBlockAt(doc.line(Math.min(doc.lines, line)).from).top - scrollDOM.clientHeight / 2;
      }
      held = { y: clientY, top: scrollDOM.scrollTop };
    };
    box.onpointermove = ({ buttons, clientY }) => {
      if (!buttons) return;
      const { scrollHeight, clientHeight } = view.scrollDOM;
      const room = Math.min(clientHeight, view.state.doc.lines * LINE) - frame.offsetHeight;
      view.scrollDOM.scrollTop = held.top + ((clientY - held.y) * (scrollHeight - clientHeight)) / Math.max(1, room);
    };
    this.update();
  }

  update = (): void => this.#view.requestMeasure({ key: this, read: this.read, write: this.write });

  read = () => {
    const { scrollDOM } = this.#view;
    const { doc } = this.#view.state;
    const { scrollTop, scrollHeight, clientHeight, clientWidth, offsetTop, offsetWidth } = scrollDOM;
    const rows = Math.floor(clientHeight / LINE);
    // 入りきらなければ、初めを見ているときは初めを、終わりを見ているときは終わりを出す
    const first = Math.round((Math.max(0, doc.lines - rows) * scrollTop) / Math.max(1, scrollHeight - clientHeight));
    const row = (height: number) => doc.lineAt(this.#view.lineBlockAtHeight(height).from).number - 1 - first;
    return { first, rows, from: row(scrollTop), to: row(scrollTop + clientHeight) + 1, top: offsetTop, height: clientHeight, right: offsetWidth - clientWidth };
  };

  write = ({ first, rows, from, to, top, height, right }: ReturnType<Minimap['read']>): void => {
    this.#first = first;
    Object.assign(this.#box.style, { top: `${top}px`, height: `${height}px`, right: `${right}px` });
    Object.assign(this.#frame.style, { top: `${from * LINE}px`, height: `${(to - from) * LINE}px` });
    const { doc } = this.#view.state;
    let shape = '';
    let y = 1;
    for (const text of doc.iterLines(first + 1, Math.min(doc.lines, first + rows) + 1)) {
      for (const { 0: run, index } of text.slice(0, WIDTH).replaceAll('\t', '  ').matchAll(/\S+/g)) shape += `M${index} ${y}h${run.length}`;
      y += LINE;
    }
    this.#shape.setAttribute('d', shape);
  };

  destroy(): void {
    this.#view.scrollDOM.removeEventListener('scroll', this.update);
    this.#box.remove();
  }
}

/** 縮図。使うときに読み込む（editor.ts）。 */
export const minimap: Extension = [
  ViewPlugin.fromClass(Minimap),
  EditorView.scrollMargins.of(() => ({ right: WIDTH })),
  EditorView.theme({
    '.cm-scroller': { paddingInlineEnd: `${WIDTH}px` },
    '.cm-minimap': { position: 'absolute', width: `${WIDTH}px`, background: 'var(--bg)', color: 'var(--muted)', cursor: 'default' },
    '.cm-minimap svg': { width: '100%', height: '100%', opacity: '0.6', stroke: 'currentColor', strokeWidth: '2' },
    '.cm-minimap div': { position: 'absolute', insetInline: '0', background: 'var(--fg)', opacity: '0.1' },
    '.cm-minimap:hover div': { opacity: '0.18' },
  }),
];
