import { closeBrackets, closeBracketsKeymap } from '@codemirror/autocomplete';
import { defaultKeymap, history, historyKeymap, indentWithTab } from '@codemirror/commands';
import { bracketMatching, foldGutter, foldKeymap, indentOnInput, indentUnit } from '@codemirror/language';
import { diff, unifiedMergeView } from '@codemirror/merge';
import { highlightSelectionMatches, searchKeymap } from '@codemirror/search';
import { Annotation, Compartment, EditorSelection, EditorState, StateEffect, Text, type ChangeSet, type Extension, type Line, type StateCommand } from '@codemirror/state';
import {
  drawSelection,
  dropCursor,
  EditorView,
  highlightActiveLine,
  highlightActiveLineGutter,
  highlightSpecialChars,
  highlightWhitespace,
  keymap,
  lineNumbers,
  rectangularSelection,
} from '@codemirror/view';
import type { FileView, OpenFile } from '../../app/documents.svelte.ts';
import { loadLanguage } from '../../app/languages.ts';
import type { EditorConfig, TerminalConfig } from '../../domain/config.ts';
import type { Translate } from '../../domain/translate.ts';
import { indentOf, withPlace } from '../../domain/document.ts';
import { findPanel } from './find-panel.svelte.ts';
import { jumping, wordHere, type Jumps } from './jump.ts';
import { noted, showNotes, type LineNote } from './notes.ts';
import { colors } from './syntax.ts';

/** 今いる所。line と column は 1 から。selected は、選んでいる文字の数 */
export interface Cursor {
  line: number;
  column: number;
  selected: number;
}

export interface EditorOptions {
  file: OpenFile;
  /** 読み上げの名前 */
  label: string;
  editor: EditorConfig;
  terminal: TerminalConfig;
  t: Translate;
  onCursor: (cursor: Cursor) => void;
  /** 折り返しを切り替える */
  onWrap: () => void;
  copy: (text: string) => void;
  jumps: Jumps;
}

/** 右クリックのメニューですること */
export type EditorAct = 'define' | 'use' | 'cut' | 'copy' | 'copy-place' | 'copy-line';

/** 直す画面。使うときに読み込む（CodeMirror は大きい）ので、import は型だけにするか、import() で行う。 */
export interface Editor {
  focus(): void;
  /** その行を真ん中に見せ、カーソルを置く。column が 0 なら、行の頭 */
  goto(line: number, column: number): void;
  find(): void;
  configure(editor: EditorConfig, terminal: TerminalConfig): void;
  /** 直せるかと、見比べる相手を、file に合わせる */
  update(): void;
  /** その種類のファイルだけに足すもの（Markdown のキーや見た目）を入れ替える */
  extend(extension: Extension): void;
  run(command: StateCommand): void;
  act(act: EditorAct): void;
  /** 選んでいる行（無ければ、カーソルの行）。1 からで、両端を含む */
  lines(): [from: number, to: number];
  /** 行の下に、メモを出す */
  note(notes: LineNote[], onEdit: (id: number) => void): void;
  close(): void;
}

/** 同じファイルを見せている画面どうしで、直しを写し合う */
interface Shown extends FileView {
  apply(changes: ChangeSet): void;
}

/** 別のタブに移っている間、取っておくもの */
interface Kept {
  state: EditorState;
  scroll: StateEffect<unknown>;
}

/** ほかの画面での直しを写したもの、ディスクのものにそろえたもの。書き留めず、写し返さない */
const synced = Annotation.define<boolean>();

const typing = new Compartment();
const mapping = new Compartment();
const looks = new Compartment();
const language = new Compartment();
const access = new Compartment();
const comparing = new Compartment();
const extra = new Compartment();

const fonts = (editor: EditorConfig, terminal: TerminalConfig): Extension => {
  const font = editor.font || terminal.font;
  return [
    EditorView.theme({ '.cm-scroller': { fontFamily: `${font && `'${font}', `}Menlo, 'Terminal CJK', monospace`, fontSize: `${editor.font_size || terminal.font_size}px` } }),
    editor.wrap ? EditorView.lineWrapping : [],
    editor.whitespace ? highlightWhitespace() : [],
  ];
};

// 改行は \n だけにする。CR の混ざったファイルの CR は、文字のまま残す（crates/files/src/text.rs）。貼り付けたものの CR は除く
const lineEnds: Extension = [EditorState.lineSeparator.of('\n'), EditorView.clipboardInputFilter.of((text) => text.replace(/\r\n?/g, '\n'))];

/** どのファイルでも同じもの */
const always: Extension = [
  lineEnds,
  lineNumbers(),
  highlightActiveLineGutter(),
  highlightSpecialChars(),
  history(),
  foldGutter(),
  drawSelection(),
  dropCursor(),
  EditorState.allowMultipleSelections.of(true),
  indentOnInput(),
  bracketMatching(),
  closeBrackets(),
  // ⌘ を押しながらのクリックは、定義へ移るのに使う（jump.ts）。カーソルを足すのは ⌥、四角く選ぶのは ⌥⇧ とドラッグ
  EditorView.clickAddsSelectionRange.of((event) => event.altKey && !event.shiftKey),
  rectangularSelection({ eventFilter: (event) => event.altKey && event.shiftKey && !event.button }),
  highlightActiveLine(),
  highlightSelectionMatches(),
  noted,
  colors,
  // ⌘F はメニューから届く（キーを変えられるように）。行へ移る欄（⌘⌥G）は英語なので使わない（⌘P に「:12」と打つ）
  keymap.of([...closeBracketsKeymap, ...defaultKeymap, ...searchKeymap.filter(({ key }) => key !== 'Mod-f' && key !== 'Mod-Alt-g'), ...historyKeymap, ...foldKeymap, indentWithTab]),
];

const cursorOf = ({ selection, doc }: EditorState): Cursor => {
  const { main } = selection;
  const line = doc.lineAt(main.head);
  return { line: line.number, column: main.head - line.from + 1, selected: selection.ranges.reduce((all, { from, to }) => all + to - from, 0) };
};

/** ディスクのものとの違いを見せる。変えた所ごとに、ディスクのものに戻すボタンを出す。 */
function against(original: string | null, t: Translate): Extension {
  if (original === null) return [];
  const mergeControls = (type: 'accept' | 'reject', act: (event: MouseEvent) => void) => {
    const button = document.createElement('button');
    button.textContent = type === 'accept' ? t('file-keep-mine') : t('file-take-theirs');
    button.onmousedown = act;
    return button;
  };
  return unifiedMergeView({ original, mergeControls, highlightChanges: true });
}

/** 前のコミットから変わった所を見せる。変えた所ごとに、元に戻すボタンを出す（⌘Z で、戻す前になる）。 */
function since(original: string, locked: boolean, t: Translate): Extension {
  const mergeControls = (type: 'accept' | 'reject', act: (event: MouseEvent) => void) => {
    // 「このまま」のボタンは、意味が無いので出さない
    if (type === 'accept') return document.createElement('span');
    const button = document.createElement('button');
    button.textContent = t('file-revert');
    button.onmousedown = act;
    return button;
  };
  // 文字のまま渡すと、エディターと違って CRLF でも分けられ、混ざっている行が、変えたことになる
  return unifiedMergeView({ original: Text.of(original.split('\n')), mergeControls: !locked && mergeControls, highlightChanges: true });
}

/** 見せる違い。外で書き換えられたものと見比べている間は、そちら */
const compared = ({ against: theirs, committed, document: now }: OpenFile, t: Translate): Extension => (theirs === null && committed !== null ? since(committed, !!now?.locked, t) : against(theirs, t));

/** before を after にする、変わった所ごとの変更。間にあるカーソルと、見ている所を、動かさないため */
const changesTo = (before: string, after: string) =>
  before === after ? [] : diff(before, after, { scanLimit: 500, timeout: 200 }).map(({ fromA, toA, fromB, toB }) => ({ from: fromA, to: toA, insert: after.slice(fromB, toB) }));

/** 選んでいる所。選んでいなければ、カーソルの行（改行も） */
function chosen({ doc, selection }: EditorState): { from: number; to: number }[] {
  const some = selection.ranges.filter(({ empty }) => !empty);
  const { from, to } = doc.lineAt(selection.main.head);
  return some.length ? some.map(({ from, to }) => ({ from, to })) : [{ from, to: Math.min(doc.length, to + 1) }];
}

/** 選んでいる行（無ければ、カーソルの行）の、初めと終わり。 */
function chosenLines({ doc, selection: { main } }: EditorState): [Line, Line] {
  const [first, last] = [doc.lineAt(main.from), doc.lineAt(main.to)];
  // 行の頭まで選んだときは、その行を含めない
  return [first, last.from === main.to && last.number > first.number ? doc.line(last.number - 1) : last];
}

/** 選んでいる行を、場所つきの文字にする。 */
function selectedLines(path: string, state: EditorState): string {
  const [first, last] = chosenLines(state);
  return withPlace(path, first.number, last.number, state.doc.sliceString(first.from, last.to));
}

export function createEditor(host: HTMLElement, { file, label, editor, terminal, t, onCursor, onWrap, copy, jumps }: EditorOptions): Editor {
  const text = file.text;
  const panel = findPanel(t);
  const kept = file.kept as Kept | null;
  const readOnly = () => EditorState.readOnly.of(!!file.document?.locked);
  const own: Extension = [
    EditorView.contentAttributes.of({ 'aria-label': label }),
    panel.extension,
    EditorView.domEventHandlers({
      // ⌥ だけと一緒の文字のキーは、macOS では文字（Ω など）を打つものなので、keymap では受けられない
      keydown: ({ altKey, metaKey, ctrlKey, shiftKey, code }) => altKey && !metaKey && !ctrlKey && !shiftKey && code === 'KeyZ' && (onWrap(), true),
      // Ctrl+クリックは、右クリックと同じ。選んだ所を、ふつうのクリックのように外さない
      mousedown: ({ button, ctrlKey }) => !button && ctrlKey,
    }),
    jumping(jumps),
    keymap.of([
      { key: 'Mod-Alt-c', run: ({ state }) => (copy(selectedLines(file.path, state)), true) },
    ]),
    EditorView.updateListener.of((update) => {
      if (update.selectionSet || update.docChanged) onCursor(cursorOf(update.state));
      if (!update.docChanged || update.transactions.every((one) => one.annotation(synced))) return;
      for (const other of file.others(shown)) (other as Shown).apply(update.changes);
      file.edited();
    }),
  ];
  const extensions = [typing.of([]), mapping.of([]), always, indentUnit.of(indentOf(text)), looks.of(fonts(editor, terminal)), language.of([]), access.of(readOnly()), comparing.of(compared(file, t)), extra.of([]), own];
  const changed = kept ? changesTo(kept.state.doc.toString(), text) : [];
  // 設定は今のものに替え、履歴とカーソルを引き継ぐ。別のタブにいる間に、ディスクのものにそろえていることもある
  const state = kept
    ? kept.state.update({ changes: changed, effects: StateEffect.reconfigure.of(extensions), annotations: synced.of(true) }).state
    : EditorState.create({ doc: text, extensions });
  const view = new EditorView({ parent: host, state, scrollTo: kept && !changed.length ? kept.scroll : undefined });
  // 選んだ所の外を右クリックしたら、カーソルをそこへ（行番号の上なら、その行へ）。メニューの操作は、カーソルの所にする
  host.addEventListener('contextmenu', ({ clientX: x, clientY: y, target }) => {
    if (!view.scrollDOM.contains(target as Node)) return;
    const at = view.posAtCoords({ x, y }, false);
    if (!view.state.selection.ranges.some(({ from, to }) => from <= at && at <= to)) view.dispatch({ selection: { anchor: at } });
  });

  const shown: Shown = {
    text: () => view.state.doc.toString(),
    replace: (next) => view.dispatch({ changes: changesTo(view.state.doc.toString(), next), annotations: synced.of(true) }),
    apply: (changes) => view.dispatch({ changes, annotations: synced.of(true) }),
  };
  const hide = file.show(shown);
  onCursor(cursorOf(view.state));
  let closed = false;
  /** 使う人だけが読み込むもの（Vim の操作と、縮図）を、入れるか外す */
  async function optional({ vim, minimap }: EditorConfig) {
    const keys = vim && (await import('./vim.ts')).vimKeys(view, () => void file.save());
    const map = minimap && (await import('./minimap.ts')).minimap;
    if (!closed) view.dispatch({ effects: [typing.reconfigure(keys || []), mapping.reconfigure(map || [])] });
  }
  if (editor.vim || editor.minimap) void optional(editor);
  void loadLanguage(file.path, view.state.doc.line(1).text).then((found) => {
    if (!closed && found) view.dispatch({ effects: language.reconfigure(found) });
  });

  return {
    focus: () => view.focus(),
    goto(line, column) {
      const { doc } = view.state;
      const { from, to } = doc.line(Math.max(1, Math.min(line, doc.lines)));
      const at = Math.min(to, from + Math.max(0, column - 1));
      view.dispatch({ selection: EditorSelection.cursor(at), effects: EditorView.scrollIntoView(at, { y: 'center' }) });
    },
    find: () => panel.open(view),
    configure(nextEditor, nextTerminal) {
      view.dispatch({ effects: looks.reconfigure(fonts(nextEditor, nextTerminal)) });
      if (nextEditor.vim !== editor.vim || nextEditor.minimap !== editor.minimap) void optional(nextEditor);
      editor = nextEditor;
    },
    update: () => view.dispatch({ effects: [access.reconfigure(readOnly()), comparing.reconfigure(compared(file, t))] }),
    extend: (extension) => view.dispatch({ effects: extra.reconfigure(extension) }),
    run(command) {
      if (!view.state.readOnly) command(view);
      view.focus();
    },
    act(act) {
      view.focus();
      const here = wordHere(view.state);
      if (act === 'define') here && jumps.define(here.word, here.line);
      else if (act === 'use') here && jumps.use(here.word);
      else if (act === 'copy-place') copy(selectedLines(file.path, view.state));
      else if (act === 'copy-line') copy(`${file.path}:${cursorOf(view.state).line}`);
      else {
        const ranges = chosen(view.state);
        copy(ranges.map(({ from, to }) => view.state.sliceDoc(from, to)).join('\n'));
        if (act === 'cut') view.dispatch({ changes: ranges, scrollIntoView: true, userEvent: 'delete.cut' });
      }
    },
    lines() {
      const [first, last] = chosenLines(view.state);
      return [first.number, last.number];
    },
    note: (notes, onEdit) => view.dispatch({ effects: showNotes.of({ notes, onEdit, keep: file.dirty }) }),
    close() {
      closed = true;
      file.kept = { state: view.state, scroll: view.scrollSnapshot() } satisfies Kept;
      hide();
      view.destroy();
    },
  };
}
