import assert from 'node:assert/strict';
import { createRequire } from 'node:module';
import { test } from 'node:test';
import { installClear } from './clear.ts';

// Node では CommonJS 版が読まれ、名前付きの import が失敗する
Object.assign(globalThis, { window: globalThis });
const { Terminal } = createRequire(import.meta.url)('@xterm/xterm');

const CLEAR = '\x1b]7998\x07';

function terminal() {
  const term = new Terminal({ cols: 20, rows: 5, scrollback: 100, allowProposedApi: true });
  installClear(term);
  const write = (output: string) => new Promise<void>((done) => term.write(output, done));
  const { buffer } = term;
  /** 遡れる行も含めた、全部の行 */
  const shown = () => Array.from({ length: buffer.active.length }, (_, y) => buffer.active.getLine(y).translateToString(true)).join('|');
  return { term, write, shown };
}
const numbered = Array.from({ length: 30 }, (_, i) => `${i}\r\n`).join('');

test('カーソルのある行だけを、一番上に残す', async () => {
  const { term, write, shown } = terminal();
  await write(`${numbered}$ ls`);
  term.scrollLines(-10);
  await write(`${CLEAR} -a\r\nfile`);
  assert.equal(shown(), '$ ls -a|file|||');
  // もう一番上にあれば、下の行も動かさない
  await write(`\x1b[H${CLEAR}`);
  assert.equal(shown(), '$ ls -a|file|||');
  await write('\r\n'.repeat(9));
  assert.equal(term.buffer.active.viewportY, term.buffer.active.baseY, '続きを追う');
});

test('幅を変えて折り返しが変わった後でも、打ちかけの行を全部残す', async () => {
  for (const [cols, expected] of [
    [8, '$ echo 1|23456789|0||'],
    [40, '$ echo 1234567890||||'],
  ] as const) {
    const { term, write, shown } = terminal();
    await write(`${'x'.repeat(30)}\r\n$ echo 1234567`);
    term.resize(cols, 5);
    // 大きさが変わると、シェルが、打ちかけの行を描き直す
    await write('\r\x1b[J$ echo 1234567890');
    await write(CLEAR);
    assert.equal(shown(), expected);
  }
});

test('全画面のプログラムの表示と、その裏の行は消さない', async () => {
  const { write, shown } = terminal();
  await write(`${numbered}\x1b[?1049h\x1b[Hfull${CLEAR}`);
  assert.equal(shown(), 'full||||');
  await write('\x1b[?1049l');
  assert.match(shown(), /^0\|1\|/);
});
