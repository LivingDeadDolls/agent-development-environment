import assert from 'node:assert/strict';
import { createRequire } from 'node:module';
import { test } from 'node:test';
import { tame } from './tame.ts';

// Node では CommonJS 版が読まれ、名前付きの import が失敗する
Object.assign(globalThis, { window: globalThis });
const { Terminal } = createRequire(import.meta.url)('@xterm/xterm');

async function shown(output: string) {
  const term = new Terminal({ cols: 10, rows: 4, scrollback: 5000, allowProposedApi: true });
  tame(term, 100);
  await new Promise<void>((done) => term.write(output, done));
  const { active } = term.buffer;
  const text = Array.from({ length: active.length }, (_, y) => active.getLine(y).translateToString(true)).join('');
  term.dispose();
  return text;
}

test('大きすぎる回数は抑え、ふつうの回数はそのまま', async () => {
  assert.equal(await shown('a\x1b[5000b'), 'a'.repeat(101));
  assert.equal(await shown('a\x1b[3b'), 'aaaa');
  // 抑えないと、何秒も固まる
  for (const final of 'STLMIZ') {
    const start = performance.now();
    await shown(`a\x1b[50000000${final}`);
    assert.ok(performance.now() - start < 1000, final);
  }
});

test('行のスクロール・挿入・削除は、画面の行数より多く繰り返さない', async () => {
  const term = new Terminal({ cols: 10, rows: 4, allowProposedApi: true });
  tame(term, 100);
  const { lines } = term._core.buffers.active;
  const { splice } = lines;
  for (const final of 'STLM') {
    let count = 0;
    lines.splice = (...args: unknown[]) => (count++, splice.apply(lines, args));
    await new Promise<void>((done) => term.write(`\x1b[99${final}`, done));
    // 1 行につき、抜くのと足すのとで 2 回
    assert.equal(count, 8, final);
  }
  term.dispose();
});

test('行数を減らして増やした後も、全画面のプログラムを描く', async () => {
  const term = new Terminal({ cols: 10, rows: 40, allowProposedApi: true });
  tame(term, 100);
  const write = (output: string) => new Promise<void>((done) => term.write(output, done));
  term.resize(10, 10);
  await write(`\x1b[?1049h${'x\r\n'.repeat(60)}`);
  const { alt } = term._core.buffers;
  assert.equal(alt.lines.maxLength, 10);
  for (const rows of [30, 12, 35]) term.resize(10, rows);
  await write('\x1b[35;1Hlast');
  assert.equal(term.buffer.active.getLine(34)?.translateToString(true), 'last');
  term.dispose();
});

test('さかのぼっている間に、中のプログラムが履歴を消して描き直しても、続きを追う', async () => {
  const term = new Terminal({ cols: 10, rows: 4, scrollback: 5000, allowProposedApi: true });
  tame(term, 100);
  const write = (output: string) => new Promise<void>((done) => term.write(output, done));
  const at = () => [term.buffer.active.viewportY, term.buffer.active.baseY];
  await write('x\r\n'.repeat(100));
  term.scrollLines(-50);
  await write('x\r\n'.repeat(10));
  assert.deepEqual(at(), [47, 107], '消していなければ、読んでいた所のまま');
  await write(`\x1b[?1049h\x1b[3J\x1b[?1049l${'x\r\n'.repeat(10)}`);
  assert.equal(at()[0], 47, '全画面のプログラムの中では、裏の位置を変えない');
  await write(`\x1b[2J\x1b[3J\x1b[H${'x\r\n'.repeat(100)}`);
  assert.equal(at()[0], at()[1]);
  term.dispose();
});

test('右下の隅から消しても、全部が消えて、続きを描く', async () => {
  for (const erase of ['\x1b[1J', '\x1b[?1J']) assert.equal(await shown(`abc\x1b[4;10H${erase}\x1b[Hnext`), 'next', JSON.stringify(erase));
  assert.equal(await shown('abc\x1b[1;2H\x1b[1J'), '  c', '隅でなければ、そこまでだけ');
});
