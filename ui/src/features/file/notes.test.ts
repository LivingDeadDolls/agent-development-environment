import assert from 'node:assert/strict';
import { test } from 'node:test';
import { moveLineDown } from '@codemirror/commands';
import { EditorSelection, EditorState } from '@codemirror/state';
import { EditorView, type DecorationSet } from '@codemirror/view';
import { noted, showNotes } from './notes.ts';

const note = (id: number, line: number) => ({ id, line, label: '', text: `${id}`, state: null });
const show = (state: EditorState, keep: boolean, ...notes: ReturnType<typeof note>[]) => state.update({ effects: showNotes.of({ notes, keep, onEdit: () => {} }) }).state;

/** メモの番号と、出ている行 */
function lines(state: EditorState): [number, number][] {
  const found: [number, number][] = [];
  for (const set of state.facet(EditorView.decorations)) {
    for (const at = (set as DecorationSet).iter(); at.value; at.next()) found.push([at.value.spec.widget.note.id, state.doc.lineAt(at.from).number]);
  }
  return found;
}

test('保存していない直しがあっても、メモは、付いている行の下に出続ける', () => {
  let state = show(EditorState.create({ doc: 'a\nb\nc\nd\n', extensions: noted }), false, note(1, 2), note(2, 4));
  assert.deepEqual(lines(state), [[1, 2], [2, 4]]);
  // 上に足した後に、もう 1 つ付ける。前のものの行は、ディスクのもの（2 と 4）のまま届く
  state = state.update({ changes: { from: 0, insert: 'new\nnew\n' } }).state;
  state = show(state, true, note(1, 2), note(2, 4), note(3, 5));
  assert.deepEqual(lines(state), [[1, 4], [3, 5], [2, 6]]);
  // 保存した後は、届いた行に出す
  assert.deepEqual(lines(show(state, false, note(1, 1))), [[1, 1]]);
});

test('行を切り取って戻しても、行ごと動かしても、メモは消えない', () => {
  const state = show(EditorState.create({ doc: 'a\nb\nc\n', extensions: noted }), false, note(1, 2));
  const cut = state.update({ changes: { from: 2, to: 4 } });
  assert.deepEqual(lines(cut.state.update({ changes: cut.changes.invert(state.doc) }).state), [[1, 2]]);
  let moved = state.update({ selection: EditorSelection.cursor(2) }).state;
  moveLineDown({ state: moved, dispatch: (transaction) => void (moved = transaction.state) });
  assert.deepEqual([moved.doc.toString(), lines(moved)], ['a\nc\nb\n', [[1, 3]]]);
});
