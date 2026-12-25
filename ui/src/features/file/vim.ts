import { Prec, type Extension } from '@codemirror/state';
import type { EditorView } from '@codemirror/view';
import { Vim, vim } from '@replit/codemirror-vim';

/** `:w` で保存する相手。命令は、全部のエディターで 1 つしか決められない */
const saving = new WeakMap<EditorView, () => void>();
Vim.defineEx('write', 'w', ({ cm6 }: { cm6: EditorView }) => saving.get(cm6)?.());

/** Vim の操作。下に、今の状態と、打っている命令を出す。使うときに読み込む（editor.ts）。 */
export function vimKeys(view: EditorView, save: () => void): Extension {
  saving.set(view, save);
  // ほかのキーより先に受ける
  return Prec.highest(vim({ status: true }));
}
