import assert from 'node:assert/strict';
import { test } from 'node:test';
import { parseNotebook } from './notebook.ts';

test('セルと出力を読み、出力は、いちばん分かりやすい形を選ぶ', () => {
  const source = {
    metadata: { language_info: { name: 'julia' } },
    cells: [
      { cell_type: 'markdown', source: ['# 題\n', '本文'] },
      {
        cell_type: 'code',
        execution_count: 3,
        source: 'print(1)',
        outputs: [
          { output_type: 'stream', name: 'stdout', text: ['\u001b[31m赤\u001b[0m\n'] },
          { output_type: 'display_data', data: { 'image/png': 'AA\nBB', 'text/plain': '<Figure>' } },
          { output_type: 'execute_result', data: { 'text/html': '<table></table>', 'text/plain': 'x' } },
          { output_type: 'error', ename: 'E', evalue: 'だめ', traceback: ['\u001b[0;31mE\u001b[0m', 'だめ'] },
          { output_type: 'display_data', data: {} },
        ],
      },
      { cell_type: 'other', source: 'x' },
    ],
  };
  assert.deepEqual(parseNotebook(JSON.stringify(source)), {
    lang: 'julia',
    cells: [
      { type: 'markdown', text: '# 題\n本文', count: null, outputs: [] },
      {
        type: 'code',
        text: 'print(1)',
        count: 3,
        outputs: [
          { type: 'text', text: '赤\n' },
          { type: 'image', url: 'data:image/png;base64,AABB' },
          { type: 'html', text: '<table></table>' },
          { type: 'error', text: 'E\nだめ' },
        ],
      },
      { type: 'raw', text: 'x', count: null, outputs: [] },
    ],
  });
});

test('壊れたものと、ノートブックでないものは、読めないと分かる', () => {
  assert.deepEqual(['{', '[]', '{"a":1}', 'null'].map(parseNotebook), [null, null, null, null]);
  assert.deepEqual(parseNotebook('{"cells":[]}'), { lang: 'python', cells: [] });
  assert.equal(parseNotebook('{"worksheets":[{"cells":[{"cell_type":"code","input":["a"],"prompt_number":1}]}]}')?.cells[0].text, 'a');
});
