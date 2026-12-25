import assert from 'node:assert/strict';
import { test } from 'node:test';
import { EditorState, type StateCommand } from '@codemirror/state';
import { reshape, step } from './edit.ts';

/** `|` の所にカーソルを置いて動かし、できた文字と、選んだ所を返す。 */
function run(source: string, command: StateCommand): [text: string, chosen: string] {
  let state = EditorState.create({ doc: source.replace('‸', ''), selection: { anchor: source.indexOf('‸') } });
  assert.ok(command({ state, dispatch: (transaction) => (state = transaction.state) }));
  return [state.doc.toString(), state.sliceDoc(state.selection.main.from, state.selection.main.to)];
}

test('字下げした表や、引用の中の表でも、周りを崩さない', () => {
  const list = '- 項目\n\n  |a‸|b|\n  |-|-|\n  |1|2|\n\n後';
  assert.deepEqual(run(list, step(1)), ['- 項目\n\n  | a   | b   |\n  | --- | --- |\n  | 1   | 2   |\n\n後', 'b']);
  assert.deepEqual(run('> | a | b |\n> | - | - |\n> | 1 | 2‸ |', step(1))[0], '> | a   | b   |\n> | --- | --- |\n> | 1   | 2   |\n> |     |     |');
  assert.deepEqual(run('- | a | b |\n  | - | - |\n  | 1‸ | 2 |', reshape('row'))[0], '- | a   | b   |\n  | --- | --- |\n  | 1   | 2   |\n  |     |     |');
});
