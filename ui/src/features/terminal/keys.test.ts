import assert from 'node:assert/strict';
import { createRequire } from 'node:module';
import { test } from 'node:test';
import { installKeys } from './keys.ts';

// Node では CommonJS 版が読まれ、名前付きの import が失敗する
Object.assign(globalThis, { window: globalThis });
const { Terminal } = createRequire(import.meta.url)('@xterm/xterm');

const key = (type: string, key: string, code: string, more = {}) => ({ type, key, code, keyCode: 0, repeat: false, shiftKey: false, ctrlKey: false, altKey: false, ...more }) as KeyboardEvent;

function terminal() {
  const term = new Terminal({ cols: 10, rows: 4, allowProposedApi: true });
  const encode = installKeys(term);
  const answers: string[] = [];
  term.onData((data: string) => answers.push(data.replaceAll('\x1b', 'ESC')));
  const write = (output: string) => new Promise<void>((done) => term.write(output, done));
  /** 今の頼みを聞く */
  const asked = async (output: string) => {
    await write(`${output}\x1b[?u`);
    return answers.splice(0).join('');
  };
  const sent = (...args: Parameters<typeof key>) => encode(key(...args), { option_as_alt: false, yen_as_backslash: false } as never)?.replaceAll('\x1b', 'ESC') ?? null;
  return { write, asked, sent };
}

// crates/terminal/src/settings.rs の試験と、同じ頼みで同じ答えになること
test('積む・外す・変える・問い合わせに、画面ごとに答える', async () => {
  for (const [output, flags] of [
    ['', 0],
    ['\x1b[>1u', 1],
    ['\x1b[>1u\x1b[>7u', 7],
    ['\x1b[>1u\x1b[>7u\x1b[<u', 1],
    ['\x1b[>1u\x1b[>7u\x1b[<2u', 0],
    ['\x1b[<9u\x1b[<0u', 0],
    ['\x1b[>1u\x1b[=5u', 5],
    ['\x1b[=1u\x1b[=4;2u', 5],
    ['\x1b[=5u\x1b[=1;3u', 4],
    ['\x1b[>1u\x1b[?1049h', 0],
    ['\x1b[>1u\x1b[?1049h\x1b[>3u\x1b[?1049l', 1],
    ['\x1b[>1u\x1bc', 0],
    [`${'\x1b[>1u'.repeat(99)}\x1b[<16u`, 0],
  ] as const)
    assert.equal(await terminal().asked(output), `ESC[?${flags}u`, JSON.stringify(output));
});

test('頼まれている間だけ、その形にする', async () => {
  const { write, sent } = terminal();
  const newline = () => sent('keydown', 'Enter', 'Enter', { shiftKey: true });
  assert.equal(newline(), null);
  await write('\x1b[>1u');
  assert.equal(newline(), 'ESC[13;2u');
  await write('\x1b[<u');
  assert.equal(newline(), null);
});

test('ふつうの画面の ⇧PageUp と ⇧PageDown は、遡るキーのまま', async () => {
  const { write, sent } = terminal();
  await write('\x1b[>3u');
  for (const type of ['keydown', 'keyup']) assert.equal(sent(type, 'PageUp', 'PageUp', { shiftKey: true }), null);
  assert.equal(sent('keydown', 'PageUp', 'PageUp'), 'ESC[5~');
  await write('\x1b[?1049h\x1b[>1u');
  assert.equal(sent('keydown', 'PageDown', 'PageDown', { shiftKey: true }), 'ESC[6;2~');
});

test('離したことは、押したことを送ったキーだけ送る', async () => {
  const { write, sent } = terminal();
  await write('\x1b[>3u');
  const up = (code: string) => sent('keyup', code.at(-1)!.toLowerCase(), code);
  // 日本語の変換に使ったキーは、押したときにはここに来ない
  assert.equal(up('KeyK'), null);
  assert.equal(sent('keydown', 'a', 'KeyA'), null, '文字は、いつものとおりに送られる');
  assert.equal(up('KeyA'), 'ESC[97;1:3u');
  assert.equal(up('KeyA'), null);
});
