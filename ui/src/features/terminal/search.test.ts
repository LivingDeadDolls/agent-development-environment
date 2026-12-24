import assert from 'node:assert/strict';
import { createRequire } from 'node:module';
import { test } from 'node:test';
import { speedUpSearch } from './search.ts';

// Node では CommonJS 版が読まれ、名前付きの import が失敗する
Object.assign(globalThis, { window: globalThis });
const require = createRequire(import.meta.url);
const { Terminal } = require('@xterm/xterm');
const { SearchAddon } = require('@xterm/addon-search');

async function searched(text: string, cols: number) {
  const terminal = new Terminal({ cols, rows: 5, scrollback: 5000, allowProposedApi: true });
  await new Promise<void>((done) => terminal.write(text, done));
  const engines = [false, true].map((fast) => {
    const addon = new SearchAddon();
    terminal.loadAddon(addon);
    if (fast) speedUpSearch(addon);
    return addon._engine;
  });
  return { terminal, engines };
}

test('折り返した行・全角・何行もの中から、部品と同じものを見つける', async () => {
  const text = ['ab日本ab'.repeat(9), 'x', 'aab', '日ab'.repeat(9), '', 'ab'].join('\r\n');
  for (const cols of [8, 16, 32]) {
    const { terminal, engines } = await searched(text, cols);
    const rows = terminal.buffer.active.baseY + terminal.rows;
    for (const term of ['ab', 'b日', 'aab', '本ab', 'none'])
      for (let row = 0; row < rows; row++)
        for (const col of [0, 1, cols - 1]) {
          const [slow, fast] = engines.map((engine) => engine.find(term, row, col));
          assert.deepEqual(fast, slow, `${cols} 桁 ${term} ${row}:${col}`);
          const around = engines.flatMap((engine) =>
            ['findNextWithSelection', 'findPreviousWithSelection'].flatMap((name) =>
              // 同じ語の続きと、打っている途中で語が伸びたとき
              [term, term.slice(0, -1)].map((before) => {
              // 画面に付けていないと選べないので、選んであるふりをする
              Object.assign(terminal, { getSelectionPosition: () => ({ start: { x: col, y: row }, end: { x: col + 1, y: row } }), clearSelection() {} });
              return engine[name](term, {}, before);
              }),
            ),
          );
          assert.deepEqual(around.slice(4), around.slice(0, 4), `${cols} 桁 ${term} ${row}:${col} から前後`);
        }
    terminal.dispose();
  }
});

test('全角の文字が行の端で折り返していても、近いほうを飛ばさない', async () => {
  // 7 桁では、2 行目の終わりに 1 ます空く
  const { terminal, engines } = await searched('ab日本ab'.repeat(2), 7);
  const col = (engine: { find(...args: unknown[]): object }) => engine.find('ab', 1, 5);
  assert.deepEqual(col(engines[1]), { term: 'ab', col: 0, row: 2, size: 2 });
  terminal.dispose();
});

test('正規表現は、折り返しをつないだ 1 行ごとに当て、同じ所を 2 度数えない', async () => {
  const { terminal, engines } = await searched(['id=12345 日本語 id=67', 'xid=8', '', 'ID=9 a'].join('\r\n'), 8);
  const [, engine] = engines;
  /** 部品が、全部に印を付けるときの探し方 */
  const all = (pattern: string, options = {}) => {
    const found = [];
    let at = engine.find(pattern, 0, 0, { regex: true, ...options });
    while (at && found.length < 99) {
      found.push(at.term);
      const over = at.col + at.term.length >= 8;
      at = engine.find(pattern, over ? at.row + 1 : at.row, over ? 0 : at.col + 1, { regex: true, ...options });
    }
    return found;
  };
  assert.deepEqual(all('\\d+'), ['12345', '67', '8', '9']);
  assert.deepEqual(all('^id=\\d'), ['id=1', 'ID=9']);
  assert.deepEqual(all('^id=\\d', { caseSensitive: true }), ['id=1']);
  assert.deepEqual(all('日.+?id'), ['日本語 id']);
  // 空の文字に当たるだけの所は、数えない
  assert.deepEqual([all('z*'), all('8*')], [[], ['8']]);
  // 上へ
  const up = [];
  let from = { x: 0, y: 6 };
  for (let i = 0; i < 4; i++) {
    Object.assign(terminal, { getSelectionPosition: () => ({ start: from, end: from }), clearSelection() {} });
    const { term, col, row } = engine.findPreviousWithSelection('\\d+', { regex: true }, '\\d+');
    up.push(term);
    from = { x: col, y: row };
  }
  assert.deepEqual(up, ['9', '8', '67', '12345']);
  terminal.dispose();
});

test('長い 1 行の中を探しても、固まらない', async () => {
  const { terminal, engines } = await searched(`${'x'.repeat(390_000)}end`, 80);
  const start = performance.now();
  assert.equal(engines[1].find('none', 0, 0), undefined);
  assert.equal(engines[1].findPreviousWithSelection('none'), undefined);
  assert.ok(engines[1].find('end', 0, 0));
  for (const pattern of ['.', 'x+', '[^x]+$']) assert.ok(engines[1].findPreviousWithSelection(pattern, { regex: true }), pattern);
  // 差し替えないと 10 秒を超える。機械が混んでいても落ちないように、余裕を持たせる
  assert.ok(performance.now() - start < 5000);
  terminal.dispose();
});
