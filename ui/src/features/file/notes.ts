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

/** 出すメモを入れ替える */
export const showNotes = StateEffect.define<{ notes: LineNote[]; onEdit: (id: number) => void }>();

const shown = StateField.define<DecorationSet>({
  create: () => Decoration.none,
  update(now, { effects, changes, state: { doc } }) {
    for (const effect of effects) {
      if (!effect.is(showNotes)) continue;
      const { notes, onEdit } = effect.value;
      const below = (note: LineNote) => Decoration.widget({ widget: new NoteWidget(note, onEdit), block: true, side: 1 }).range(doc.line(Math.max(1, Math.min(doc.lines, note.line))).to);
      return Decoration.set(notes.map(below), true);
    }
    // 直している間も、同じ行に付いていく
    return now.map(changes);
  },
  provide: (field) => EditorView.decorations.from(field),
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
