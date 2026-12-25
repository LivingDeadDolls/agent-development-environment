import { StateEffect, StateField, type Extension } from '@codemirror/state';
import { Decoration, EditorView, WidgetType, type DecorationSet } from '@codemirror/view';

/** 行の下に出すメモ */
export interface LineNote {
  id: number;
  /** この行の下に出す（1 から） */
  line: number;
  /** 読み上げの名前 */
  label: string;
  text: string;
  /** 上に薄く出す文（送信済みなど） */
  state: string | null;
}

class NoteWidget extends WidgetType {
  readonly note: LineNote;
  readonly onEdit: (id: number) => void;
  constructor(note: LineNote, onEdit: (id: number) => void) {
    super();
    this.note = note;
    this.onEdit = onEdit;
  }
  override eq({ note }: NoteWidget): boolean {
    return note.id === this.note.id && note.text === this.note.text && note.state === this.note.state;
  }
  override toDOM(): HTMLElement {
    const { id, label, text, state } = this.note;
    const card = document.createElement('button');
    card.type = 'button';
    card.className = 'cm-note';
    card.setAttribute('aria-label', label);
    card.onclick = () => this.onEdit(id);
    if (state) card.append(Object.assign(document.createElement('small'), { textContent: state }));
    card.append(text);
    return card;
  }
  // 押したことは、エディターではなく、ここで受ける
  override ignoreEvent(): boolean {
    return true;
  }
}

/** 出すメモを入れ替える。keep なら（保存していない直しがある）、もう出しているものは、今の行のままにする */
export const showNotes = StateEffect.define<{ notes: LineNote[]; keep: boolean; onEdit: (id: number) => void }>();

/** at は、付いている行の終わり。直している間も、同じ行に付いていく。切り取って戻しても、行ごと動かしても、消えない */
type Placed = { widget: NoteWidget; at: number }[];

const shown = StateField.define<{ placed: Placed; look: DecorationSet }>({
  create: () => ({ placed: [], look: Decoration.none }),
  update(now, { effects, changes, docChanged, state: { doc } }) {
    let { placed } = now;
    if (docChanged && placed.length) placed = placed.map(({ widget, at }) => ({ widget, at: changes.mapPos(at, -1) }));
    for (const effect of effects) {
      if (!effect.is(showNotes)) continue;
      const { notes, keep, onEdit } = effect.value;
      const known = keep ? new Map(placed.map(({ widget, at }) => [widget.note.id, at])) : null;
      placed = notes.map((note) => ({ widget: new NoteWidget(note, onEdit), at: known?.get(note.id) ?? doc.line(Math.max(1, Math.min(doc.lines, note.line))).to }));
    }
    if (placed === now.placed) return now;
    return { placed, look: Decoration.set(placed.map(({ widget, at }) => Decoration.widget({ widget, block: true, side: 1 }).range(doc.lineAt(at).to)), true) };
  },
  provide: (field) => EditorView.decorations.from(field, ({ look }) => look),
});

export const noted: Extension = [
  shown,
  EditorView.theme({
    '.cm-note': {
      display: 'block',
      boxSizing: 'border-box',
      width: 'min(100%, 720px)',
      padding: 'var(--space-1) var(--space-3)',
      borderInlineStart: '2px solid var(--accent)',
      background: 'var(--panel)',
      color: 'var(--fg)',
      fontFamily: "-apple-system, BlinkMacSystemFont, 'Hiragino Sans', sans-serif",
      textAlign: 'start',
      whiteSpace: 'pre-wrap',
    },
    '.cm-note small': { display: 'block', color: 'var(--muted)' },
  }),
];
