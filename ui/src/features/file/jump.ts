import { StateEffect, StateField, type EditorState, type Extension } from '@codemirror/state';
import { Decoration, EditorView, keymap, type DecorationSet } from '@codemirror/view';

/** 名前の上でできること。 */
export interface Jumps {
  /** 定義へ移る。line は、その名前のある行 */
  define(word: string, line: number): void;
  /** 使っている所を探す */
  use(word: string): void;
  /** 移る前にいた所（-1）か、戻る前にいた所（1）へ */
  step(by: 1 | -1): void;
}

/** ⌘ を押しながら乗せている名前 */
const pointed = StateEffect.define<{ from: number; to: number } | null>();
const underline = StateField.define<DecorationSet>({
  create: () => Decoration.none,
  update(shown, { effects, changes }) {
    for (const effect of effects) if (effect.is(pointed)) return effect.value ? Decoration.set(Decoration.mark({ class: 'cm-jump' }).range(effect.value.from, effect.value.to)) : Decoration.none;
    return shown.map(changes);
  },
  provide: (field) => EditorView.decorations.from(field),
});

/** カーソルのある所の、名前と行。 */
export function wordHere(state: EditorState): { word: string; line: number } | null {
  const range = state.wordAt(state.selection.main.head);
  return range && { word: state.sliceDoc(range.from, range.to), line: state.doc.lineAt(range.from).number };
}

/** ⌘ を押しながらのクリックと F12 で定義へ、⇧F12 で使っている所へ。⌃- で、移る前の所に戻る。 */
export function jumping(jumps: Jumps): Extension {
  const define = (state: EditorState) => {
    const here = wordHere(state);
    if (here) jumps.define(here.word, here.line);
    return !!here;
  };
  const point = (view: EditorView, event: MouseEvent | null) => {
    const at = event?.metaKey ? view.posAtCoords(event) : null;
    const range = at === null ? null : view.state.wordAt(at);
    const shown = view.state.field(underline).iter();
    if (range ? shown.from !== range.from || !shown.value : shown.value) view.dispatch({ effects: pointed.of(range) });
  };
  return [
    underline,
    EditorView.domEventHandlers({
      mousemove: (event, view) => point(view, event),
      mouseleave: (_, view) => point(view, null),
      keyup: (event, view) => event.key === 'Meta' && point(view, null),
      mousedown(event, view) {
        if (event.button || !event.metaKey || event.shiftKey || event.altKey || event.ctrlKey) return false;
        const at = view.posAtCoords(event);
        point(view, null);
        if (at === null || !view.state.wordAt(at)) return false;
        // 移った先から戻ると、押した所に来るように
        view.dispatch({ selection: { anchor: at } });
        return define(view.state);
      },
    }),
    keymap.of([
      { key: 'F12', run: ({ state }) => define(state) },
      {
        key: 'Shift-F12',
        run({ state }) {
          const here = wordHere(state);
          if (here) jumps.use(here.word);
          return !!here;
        },
      },
      { key: 'Ctrl--', run: () => (jumps.step(-1), true) },
      { key: 'Ctrl-Shift--', run: () => (jumps.step(1), true) },
    ]),
    EditorView.theme({ '.cm-jump': { textDecoration: 'underline', cursor: 'pointer' } }),
  ];
}
