/** セルの出力 1 つ。image は画像の URL（data:）、html は表など、error は失敗の記録 */
export type Output = { type: 'text' | 'error' | 'html'; text: string } | { type: 'image'; url: string };
export interface NotebookCell {
  type: 'markdown' | 'code' | 'raw';
  text: string;
  /** 何番目に動かしたか。動かしていなければ null */
  count: number | null;
  outputs: Output[];
}
export interface Notebook {
  /** コードの言語の名前 */
  lang: string;
  cells: NotebookCell[];
}

type Json = Record<string, unknown>;
const object = (value: unknown): Json => (typeof value === 'object' && value !== null ? (value as Json) : {});
const list = (value: unknown): unknown[] => (Array.isArray(value) ? value : []);
/** 文字は、行ごとの並びで入っていることがある */
const text = (value: unknown): string => (Array.isArray(value) ? value.join('') : typeof value === 'string' ? value : '');
/** 色を付ける印（ESC [ … m）を除く */
const plain = (value: string): string => value.replace(/\u001b\[[\d;]*[A-Za-z]/g, '');

/** 出力の、いちばん分かりやすい形を選ぶ */
function outputOf(raw: unknown): Output | null {
  const output = object(raw);
  if (output.output_type === 'stream') return { type: 'text', text: plain(text(output.text)) };
  if (output.output_type === 'error') return { type: 'error', text: plain(list(output.traceback).join('\n')) || `${text(output.ename)}: ${text(output.evalue)}` };
  const data = object(output.data);
  for (const kind of ['image/png', 'image/jpeg', 'image/gif', 'image/webp']) if (data[kind]) return { type: 'image', url: `data:${kind};base64,${text(data[kind]).replace(/\s/g, '')}` };
  if (data['image/svg+xml']) return { type: 'image', url: `data:image/svg+xml;charset=utf-8,${encodeURIComponent(text(data['image/svg+xml']))}` };
  if (data['text/html']) return { type: 'html', text: text(data['text/html']) };
  const shown = text(data['text/markdown'] ?? data['text/plain']);
  return shown ? { type: 'text', text: plain(shown) } : null;
}

/** ノートブック（.ipynb）を読む。JSON でないか、セルが無ければ null。 */
export function parseNotebook(source: string): Notebook | null {
  let root: Json;
  try {
    root = object(JSON.parse(source));
  } catch {
    return null;
  }
  // 古い形（nbformat 3）では、worksheets の中にある
  const cells = Array.isArray(root.cells) ? root.cells : list(object(list(root.worksheets)[0]).cells);
  if (!Array.isArray(root.cells) && !cells.length) return null;
  const meta = object(root.metadata);
  const lang = text(object(meta.language_info).name) || text(object(meta.kernelspec).language) || 'python';
  return {
    lang,
    cells: cells.map((raw): NotebookCell => {
      const cell = object(raw);
      const type = cell.cell_type === 'markdown' || cell.cell_type === 'code' ? cell.cell_type : 'raw';
      const count = cell.execution_count ?? cell.prompt_number;
      return { type, text: text(cell.source ?? cell.input), count: typeof count === 'number' ? count : null, outputs: list(cell.outputs).flatMap((output) => outputOf(output) ?? []) };
    }),
  };
}
