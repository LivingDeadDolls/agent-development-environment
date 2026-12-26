import assert from 'node:assert/strict';
import { createRequire } from 'node:module';
import { test } from 'node:test';
import { speedUpSearch } from './search.ts';

// Node では CommonJS 版が読まれ、名前付きの import が失敗する
Object.assign(globalThis, { window: globalThis });
const require = createRequire(import.meta.url);
const { Terminal } = require('@xterm/xterm');
const { SearchAddon } = require('@xterm/addon-search');

async function searched(text: string, cols: number, scrollback = 5000) {
  const terminal = new Terminal({ cols, rows: 5, scrollback, allowProposedApi: true });
  await new Promise<void>((done) => terminal.write(text, done));
  const addons = [false, true].map((fast) => {
    const addon = new SearchAddon();
    terminal.loadAddon(addon);
    if (fast) speedUpSearch(addon);
    return addon;
  });
  return { terminal, addons, engines: addons.map((addon) => addon._engine) };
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

test('折り返した行のすべての一致に印を付けても、一致ごとに先頭まで読み直さない', async () => {
  const line = 'ab..日ab'.repeat(200);
  const { terminal, addons } = await searched(`x\r\n${line}\r\n\r\n${line}`, 8);
  const buffer = terminal.buffer.active;
  const getLine = buffer.getLine.bind(buffer);
  let reads = 0;
  buffer.getLine = (row: number) => {
    reads++;
    return getLine(row);
  };
  const addon = addons[1];
  addon._highlightAllMatches('ab', {});
  const results = addon._resultTracker.searchResults;
  terminal.dispose();
  const rows = Array.from({ length: 400 }, (_, i) => i + (i < 200 ? 1 : 2));
  assert.deepEqual(results, rows.flatMap((row) => [0, 6].map((col) => ({ term: 'ab', row, col, size: 2 }))));
  // 1 件ごとに先頭へ戻ると 8 万回を超える
  assert.ok(reads < 10_000, `getLine: ${reads}`);
});

test('折り返しの先頭が流れて消えた後も、出力や幅が変わるたびに部品と同じ所に印を付ける', async () => {
  const { terminal, addons } = await searched(`${'ab..'.repeat(24)}\r\nab`, 8, 3);
  assert.ok(terminal.buffer.active.getLine(0).isWrapped);
  const compare = () => {
    const [slow, fast] = addons.map((addon) => {
      addon._highlightAllMatches('ab', {});
      return addon._resultTracker.searchResults;
    });
    assert.ok(slow.length > 1);
    assert.deepEqual(fast, slow);
  };
  compare();
  await new Promise<void>((done) => terminal.write('\r\nab..ab..ab..ab', done));
  compare();
  terminal.resize(12, 5);
  compare();
  terminal.dispose();
});

test('長い 1 行の中を探しても、固まらない', async () => {
  const { terminal, engines } = await searched(`${'x'.repeat(390_000)}end`, 80);
  const start = performance.now();
  assert.equal(engines[1].find('none', 0, 0), undefined);
  assert.equal(engines[1].findPreviousWithSelection('none'), undefined);
  assert.ok(engines[1].find('end', 0, 0));
  assert.deepEqual(engines[1].find('end', 4875, 0), { term: 'end', row: 4875, col: 0, size: 3 });
  // 差し替えないと 10 秒を超える。機械が混んでいても落ちないように、余裕を持たせる
  assert.ok(performance.now() - start < 5000);
  terminal.dispose();
});
