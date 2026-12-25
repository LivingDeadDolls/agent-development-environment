import { syntaxTree } from '@codemirror/language';
import type { Extension, Range } from '@codemirror/state';
import { Decoration, EditorView, ViewPlugin, WidgetType, type DecorationSet, type ViewUpdate } from '@codemirror/view';

/**
 * Markdown を、見た目のまま書けるようにする。元の文字は変えず、印（# や **）を隠して、大きさや太さで見せる。
 * カーソルが来た所だけ、元の文字に戻る。どんな書き方でも、壊れることは無い。
 */
export interface LookOptions {
  /** 画像の場所 → 読める URL。外の画像は読まない（書かれた URL に、見たことが伝わる）ので null */
  image: (source: string) => string | null;
  /** チェックの読み上げの名前 */
  check: string;
}

class Check extends WidgetType {
  readonly on: boolean;
  readonly label: string;
  constructor(on: boolean, label: string) {
    super();
    this.on = on;
    this.label = label;
  }
  override eq = (other: Check) => other.on === this.on;
  override toDOM(view: EditorView): HTMLElement {
    const box = document.createElement('input');
    box.type = 'checkbox';
    box.checked = this.on;
    box.disabled = view.state.readOnly;
    box.className = 'md-check';
    box.ariaLabel = this.label;
    box.onclick = (event) => {
      event.preventDefault();
      const at = view.posAtDOM(box);
      view.dispatch({ changes: { from: at + 1, to: at + 2, insert: this.on ? ' ' : 'x' }, userEvent: 'input' });
    };
    return box;
  }
  override ignoreEvent = () => true;
}

class Mark extends WidgetType {
  readonly kind: 'bullet' | 'rule';
  constructor(kind: 'bullet' | 'rule') {
    super();
    this.kind = kind;
  }
  override eq = (other: Mark) => other.kind === this.kind;
  override toDOM(): HTMLElement {
    const mark = document.createElement('span');
    mark.className = `md-${this.kind}`;
    return mark;
  }
}

class Picture extends WidgetType {
  readonly url: string;
  readonly alt: string;
  constructor(url: string, alt: string) {
    super();
    this.url = url;
    this.alt = alt;
  }
  override eq = (other: Picture) => other.url === this.url && other.alt === this.alt;
  override toDOM(view: EditorView): HTMLElement {
    const image = document.createElement('img');
    image.className = 'md-image';
    image.src = this.url;
    image.alt = this.alt;
    // 高さが決まってから、送る量を計り直す
    image.onload = () => view.requestMeasure();
    return image;
  }
  // 押すと、カーソルが来て、元の文字に戻る
  override ignoreEvent = () => false;
}

const hidden = Decoration.replace({});
const bullet = Decoration.replace({ widget: new Mark('bullet') });
const rule = Decoration.replace({ widget: new Mark('rule') });
const lines = Object.fromEntries(['h1', 'h2', 'h3', 'h4', 'h5', 'h6', 'quote', 'code', 'table', 'front'].map((name) => [name, Decoration.line({ class: `md-${name}` })]));

function decorations(view: EditorView, { image, check }: LookOptions): DecorationSet {
  const { state } = view;
  const { doc, selection } = state;
  const all: Range<Decoration>[] = [];
  /** 使っている所が触れているか */
  const near = (from: number, to: number) => view.hasFocus && selection.ranges.some((range) => range.from <= to && range.to >= from);
  const nearLine = (at: number) => near(doc.lineAt(at).from, doc.lineAt(at).to);
  /** 置き換える。改行をまたぐと、CodeMirror が誤りにして、全体の見た目が付かなくなる */
  const replace = (decoration: Decoration, from: number, to: number) => void (from < to && doc.lineAt(from).to >= to && all.push(decoration.range(from, to)));
  const hide = (from: number, to: number) => replace(hidden, from, to);
  /** 後ろの空白 1 つも */
  const withSpace = (to: number) => (doc.sliceString(to, to + 1) === ' ' ? to + 1 : to);
  const dress = (name: string, from: number, to: number) => {
    for (let at = doc.lineAt(from); ; at = doc.line(at.number + 1)) {
      all.push(lines[name].range(at.from));
      if (at.to >= to || at.number === doc.lines) return;
    }
  };

  for (const visible of view.visibleRanges) {
    syntaxTree(state).iterate({
      ...visible,
      enter({ name, from, to, node }) {
        const parent = node.parent;
        const heading = /^(?:ATX|Setext)Heading(\d)$/.exec(name);
        if (heading) dress(`h${heading[1]}`, from, from);
        else if (name === 'Blockquote') dress('quote', from, to);
        else if (name === 'FencedCode' || name === 'CodeBlock') dress('code', from, to);
        else if (name === 'Table') dress('table', from, to);
        else if (name === 'Frontmatter') {
          dress('front', from, to);
          return false;
        } else if (name === 'HorizontalRule') {
          if (!nearLine(from)) replace(rule, from, to);
        } else if (name === 'HeaderMark') {
          // 見出しの下に引いた線（===）は、残す
          if (parent?.name.startsWith('ATX') && !nearLine(from)) hide(from, from === parent.from ? withSpace(to) : to);
        } else if (name === 'QuoteMark') {
          if (!nearLine(from)) hide(from, withSpace(to));
        } else if (name === 'EmphasisMark' || name === 'StrikethroughMark' || (name === 'CodeMark' && parent?.name === 'InlineCode')) {
          if (parent && !near(parent.from, parent.to)) hide(from, to);
        } else if (name === 'Escape') {
          if (!near(from, to)) hide(from, from + 1);
        } else if (name === 'ListMark') {
          if (node.nextSibling?.name === 'Task') {
            if (!nearLine(from)) hide(from, withSpace(to));
          } else if (parent?.parent?.name === 'BulletList' && !nearLine(from)) replace(bullet, from, to);
        } else if (name === 'TaskMarker') {
          if (!near(from, to)) replace(Decoration.replace({ widget: new Check(/x/i.test(doc.sliceString(from, to)), check) }), from, to);
        } else if (name === 'Link' && !near(from, to)) {
          // [文字](URL) か [文字][名前] の、文字だけを残す。[必須] のように、かっこだけのものは、書いたまま
          const marks = node.getChildren('LinkMark');
          if (marks.length > 1 && (node.getChild('URL') || node.getChild('LinkLabel'))) {
            hide(from, marks[0].to);
            hide(marks[1].from, to);
          }
        } else if (name === 'Image') {
          const source = node.getChild('URL');
          const url = source && image(doc.sliceString(source.from, source.to));
          const [start, end] = node.getChildren('LinkMark');
          if (url && end && !near(from, to)) replace(Decoration.replace({ widget: new Picture(url, doc.sliceString(start.to, end.from)) }), from, to);
          return false;
        }
        return undefined;
      },
    });
  }
  return Decoration.set(all, true);
}

const theme = EditorView.theme({
  '.cm-gutters': { display: 'none' },
  '.cm-content': { maxWidth: '860px', marginInline: 'auto', padding: 'var(--space-4) var(--space-5)', fontFamily: 'system-ui, sans-serif' },
  '.cm-line': { lineHeight: '1.8' },
  '.cm-activeLine': { background: 'none' },
  '.md-h1, .md-h2, .md-h3, .md-h4, .md-h5, .md-h6': { paddingBlockStart: 'var(--space-3)', fontWeight: '600' },
  '.md-h1': { fontSize: '1.75em' },
  '.md-h2': { fontSize: '1.45em' },
  '.md-h3': { fontSize: '1.2em' },
  '.md-quote': { borderInlineStart: '3px solid var(--line)', paddingInlineStart: 'var(--space-3)', color: 'var(--muted)' },
  // 桁をそろえて書くもの
  '.md-code, .md-table, .md-front': { fontFamily: "Menlo, 'Terminal CJK', monospace", fontSize: '0.92em' },
  '.md-code': { background: 'color-mix(in srgb, var(--raised) 70%, transparent)', paddingInline: 'var(--space-3)' },
  '.md-front': { color: 'var(--muted)' },
  '.md-bullet::before': { content: "'•'", color: 'var(--muted)' },
  '.md-rule': { display: 'inline-block', width: '100%', borderBlockStart: '1px solid var(--line)', verticalAlign: 'middle' },
  '.md-check': { marginInlineEnd: 'var(--space-2)', accentColor: 'var(--done)', verticalAlign: '-1px' },
  '.md-image': { display: 'block', maxWidth: '100%', maxHeight: '420px', borderRadius: 'var(--radius-m)' },
});

export function look(options: LookOptions): Extension {
  const plugin = ViewPlugin.fromClass(
    class {
      decorations: DecorationSet;
      constructor(view: EditorView) {
        this.decorations = decorations(view, options);
      }
      update({ view, changes, docChanged, viewportChanged, selectionSet, focusChanged, startState, state }: ViewUpdate) {
        // 日本語の変換の途中で、打っている所の周りを作り直すと、変換が途切れる
        if (view.composing) this.decorations = this.decorations.map(changes);
        else if (docChanged || viewportChanged || selectionSet || focusChanged || syntaxTree(startState) !== syntaxTree(state)) this.decorations = decorations(view, options);
      }
    },
    { decorations: (one) => one.decorations },
  );
  return [plugin, theme, EditorView.lineWrapping];
}
