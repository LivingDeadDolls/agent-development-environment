import { autocompletion, type Completion, type CompletionContext, type CompletionResult } from '@codemirror/autocomplete';
import { syntaxTree } from '@codemirror/language';
import { EditorSelection, Prec, type EditorState, type Extension, type StateCommand, type TransactionSpec } from '@codemirror/state';
import { EditorView, keymap } from '@codemirror/view';
import { cellRange, columnAt, formatTable, isRow, isRule, leadOf, nextCell, splitRow, type At } from '../../../domain/markdown-table.ts';
import type { Translate } from '../../../domain/translate.ts';

/** 選んだ文字を、印で囲む。もう囲んであれば外す。何も選んでいなければ、印の間にカーソルを置く。 */
export const wrap =
  (mark: string): StateCommand =>
  ({ state, dispatch }) => {
    const size = mark.length;
    const change = state.changeByRange((range) => {
      const { from, to } = range;
      const around = (start: number, end: number) => state.sliceDoc(start, start + size) === mark && state.sliceDoc(end - size, end) === mark && end - start >= size * 2;
      // 印の外側を選んでいるか、内側を選んでいるか
      if (around(from, to)) return { changes: [{ from, to: from + size }, { from: to - size, to }], range: EditorSelection.range(from, to - size * 2) };
      if (from >= size && around(from - size, to + size)) return { changes: [{ from: from - size, to: from }, { from: to, to: to + size }], range: EditorSelection.range(from - size, to - size) };
      return { changes: [{ from, insert: mark }, { from: to, insert: mark }], range: EditorSelection.range(from + size, to + size) };
    });
    dispatch(state.update(change, { userEvent: 'input', scrollIntoView: true }));
    return true;
  };

/** 行の頭の印を付け替える。もう同じ印なら外す。 */
export const lead =
  (mark: string): StateCommand =>
  ({ state, dispatch }) => {
    const OTHER = /^(#{1,6} |> |[-*+] \[[ xX]\] |[-*+] |\d+[.)] )/;
    const done = new Set<number>();
    const changes = state.selection.ranges.flatMap(({ from, to }) => {
      const all = [];
      for (let at = state.doc.lineAt(from); at.from <= to; at = state.doc.line(at.number + 1)) {
        if (!done.has(at.number)) {
          done.add(at.number);
          const now = OTHER.exec(at.text)?.[0] ?? '';
          all.push({ from: at.from, to: at.from + now.length, insert: now === mark ? '' : mark });
        }
        if (at.number === state.doc.lines) break;
      }
      return all;
    });
    dispatch(state.update({ changes, userEvent: 'input', scrollIntoView: true }));
    return true;
  };

/** 選んだ文字をリンクにし、URL を打てるようにする。 */
export const link: StateCommand = ({ state, dispatch }) => {
  const change = state.changeByRange(({ from, to }) => {
    const text = state.sliceDoc(from, to);
    // 選んだものが URL なら、文字のほうを打つ
    if (/^https?:\/\/\S+$/.test(text)) return { changes: [{ from, insert: '[](' }, { from: to, insert: ')' }], range: EditorSelection.cursor(from + 1) };
    const at = to + 3;
    return { changes: [{ from, insert: '[' }, { from: to, insert: ']()' }], range: EditorSelection.cursor(at) };
  });
  dispatch(state.update(change, { userEvent: 'input', scrollIntoView: true }));
  return true;
};

/** カーソルのある表 */
interface Table {
  /** 見出しの行の番号 */
  first: number;
  rows: string[][];
  at: At;
  /** 見出しの行と、ほかの行の、表より前の部分（字下げなど） */
  leads: [string, string];
}

function tableAt({ doc, selection: { main } }: EditorState): Table | null {
  const line = doc.lineAt(main.head);
  if (!isRow(line.text)) return null;
  let [first, last] = [line.number, line.number];
  while (first > 1 && isRow(doc.line(first - 1).text)) first--;
  while (last < doc.lines && isRow(doc.line(last + 1).text)) last++;
  const lines = Array.from({ length: last - first + 1 }, (_, i) => doc.line(first + i).text);
  const [head, below] = [leadOf(lines[0]), leadOf(lines[1] ?? '')];
  const inside = (text: string) => text.slice(leadOf(text).length);
  if (last === first || !isRule(inside(lines[1]))) return null;
  const lead = leadOf(line.text).length;
  return { first, rows: lines.map(inside).map(splitRow), at: { row: line.number - first, column: columnAt(line.text.slice(lead), Math.max(0, main.head - line.from - lead)) }, leads: [head, below] };
}

/** 表を書き直し、セルの中身を選ぶ。 */
function redraw({ doc }: EditorState, { first, rows: { length: count }, leads: [head, below] }: Table, rows: string[][], { row, column }: At): TransactionSpec {
  const cells = formatTable(rows);
  const lines = cells.map((line, i) => (i ? below : head) + line);
  const from = doc.line(first).from;
  const start = from + lines.slice(0, row).reduce((all, line) => all + line.length + 1, 0) + (row ? below : head).length;
  const cell = cellRange(cells[row], column);
  return { changes: { from, to: doc.line(first + count - 1).to, insert: lines.join('\n') }, selection: EditorSelection.range(start + cell.from, start + cell.to), scrollIntoView: true, userEvent: 'input' };
}

/** 表の中の Tab と ⇧Tab。隣のセルへ移り、桁をそろえる。 */
export const step =
  (by: 1 | -1): StateCommand =>
  ({ state, dispatch }) => {
    const table = tableAt(state);
    const next = table && nextCell(table.rows, table.at, by);
    if (!table) return false;
    if (!next) return true;
    const rows = next.grown ? [...table.rows, table.rows[0].map(() => '')] : table.rows;
    dispatch(state.update(redraw(state, table, rows, next)));
    return true;
  };

/** 表の中の Enter。下の行の、同じ列へ。最後の行なら、行を足す。空の行で押すと、行を消して、表から出る。 */
const down: StateCommand = ({ state, dispatch }) => {
  const table = tableAt(state);
  if (!table) return false;
  const { first, rows, at } = table;
  if (at.row > 1 && at.row === rows.length - 1 && rows[at.row].every((cell) => !cell)) {
    const line = state.doc.line(first + at.row);
    dispatch(state.update({ changes: { from: line.from, to: line.to }, selection: { anchor: line.from }, userEvent: 'delete' }));
    return true;
  }
  const row = Math.max(2, at.row + 1);
  const grown = row >= rows.length ? [...rows, rows[0].map(() => '')] : rows;
  dispatch(state.update(redraw(state, table, grown, { row, column: at.column })));
  return true;
};

/** 表の行と列を、足す・消す。表の中でなければ、何もしない。 */
export const reshape =
  (what: 'row' | 'column' | 'no-row' | 'no-column'): StateCommand =>
  ({ state, dispatch }) => {
    const table = tableAt(state);
    if (!table) return false;
    const { rows, at } = table;
    const row = Math.max(1, at.row);
    let next = rows;
    let to = at;
    if (what === 'row') [next, to] = [rows.toSpliced(row + 1, 0, rows[0].map(() => '')), { ...at, row: row + 1 }];
    else if (what === 'column') [next, to] = [rows.map((cells, i) => cells.toSpliced(at.column + 1, 0, i === 1 ? '---' : '')), { ...at, column: at.column + 1 }];
    else if (what === 'no-row' && at.row > 1) [next, to] = [rows.toSpliced(at.row, 1), { ...at, row: at.row < rows.length - 1 ? at.row : at.row === 2 ? 0 : at.row - 1 }];
    else if (what === 'no-column' && rows[0].length > 1) [next, to] = [rows.map((cells) => cells.toSpliced(at.column, 1)), { ...at, column: Math.max(0, at.column - 1) }];
    dispatch(state.update(redraw(state, table, next, to)));
    return true;
  };

/** 入れた後の、カーソルの場所の印。文書には出てこない文字 */
const HERE = '\ue000';
/** 「/」で入れるもの。 */
const pieces = (t: Translate): [label: string, text: string][] => [
  [t('md-h1'), `# ${HERE}`],
  [t('md-h2'), `## ${HERE}`],
  [t('md-h3'), `### ${HERE}`],
  [t('md-list'), `- ${HERE}`],
  [t('md-numbers'), `1. ${HERE}`],
  [t('md-checks'), `- [ ] ${HERE}`],
  [t('md-quote'), `> ${HERE}`],
  [t('md-code-block'), `\`\`\`${HERE}\n\n\`\`\``],
  [t('md-table'), `| ${HERE} |  |\n| --- | --- |\n|  |  |`],
  [t('md-diagram'), `\`\`\`mermaid\nflowchart LR\n  A[${HERE}] --> B\n\`\`\``],
  [t('md-math'), `$$\n${HERE}\n$$`],
  [t('md-fold'), `<details>\n<summary>${HERE}</summary>\n\n\n\n</details>`],
  [t('md-rule'), `---\n${HERE}`],
];

/** 行の頭で「/」を打つと出る一覧。日本語の名前でも、英語の名前でも絞り込める。 */
const slash =
  (t: Translate) =>
  ({ state, pos, explicit }: CompletionContext): CompletionResult | null => {
    const line = state.doc.lineAt(pos);
    const found = /^(\s*(?:[-*+>] )?)\/(\S*)$/.exec(state.sliceDoc(line.from, pos));
    if (!found || (explicit && !found[2])) return null;
    // コードの中では出さない（パスを書いていることがある）
    for (let node = syntaxTree(state).resolveInner(pos, -1) as { name: string; parent: unknown } | null; node; node = node.parent as typeof node) if (/Code|HTML/.test(node.name)) return null;
    const from = line.from + found[1].length;
    const option = ([label, text]: [string, string]): Completion => ({
      label: `/${label}`,
      displayLabel: label,
      apply(view, _, start, end) {
        const at = text.indexOf(HERE);
        view.dispatch({ changes: { from: start, to: end, insert: text.replace(HERE, '') }, selection: { anchor: start + at }, userEvent: 'input.complete', scrollIntoView: true });
      },
    });
    return { from, options: pieces(t).map(option), validFor: /^\/\S*$/ };
  };

export interface EditOptions {
  t: Translate;
  /** 貼り付けた画像を置き、書く文字を返す。置けなければ null */
  onImage: (image: File) => Promise<string | null>;
}

/** Markdown を書くための、キーと一覧と貼り付け。 */
export const editing = ({ t, onImage }: EditOptions): Extension => [
  autocompletion({ override: [slash(t)], icons: false }),
  Prec.high(
    keymap.of([
      { key: 'Mod-b', run: wrap('**') },
      { key: 'Mod-i', run: wrap('*') },
      { key: 'Mod-Shift-x', run: wrap('~~') },
      { key: 'Mod-e', run: wrap('`') },
      { key: 'Mod-k', run: link },
      { key: 'Tab', run: step(1), shift: step(-1) },
      { key: 'Enter', run: down },
    ]),
  ),
  EditorView.contentAttributes.of({ spellcheck: 'true' }),
  EditorView.domEventHandlers({
    paste(event, view) {
      const image = [...(event.clipboardData?.files ?? [])].find(({ type }) => type.startsWith('image/'));
      // 文字も入っていれば（表計算など）、文字のほうを貼る
      if (!image || view.state.readOnly || event.clipboardData?.getData('text/plain')) return false;
      void onImage(image).then((text) => text && view.dispatch(view.state.replaceSelection(text), { userEvent: 'input.paste' }));
      return true;
    },
  }),
  EditorView.theme({
    '.cm-tooltip.cm-tooltip-autocomplete': { padding: 'var(--space-1) 0', border: '1px solid var(--line)', borderRadius: 'var(--radius-m)', background: 'var(--panel)', boxShadow: 'var(--shadow-float)' },
    '.cm-tooltip.cm-tooltip-autocomplete > ul': { fontFamily: 'inherit', fontSize: 'var(--text-m)' },
    '.cm-tooltip.cm-tooltip-autocomplete > ul > li': { padding: '4px var(--space-3)' },
    '.cm-tooltip.cm-tooltip-autocomplete > ul > li[aria-selected]': { background: 'var(--raised)', color: 'var(--fg)' },
  }),
];
