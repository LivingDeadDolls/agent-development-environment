import assert from 'node:assert/strict';
import { test } from 'node:test';
import { pastedText, replacedKey } from './terminal-input.ts';

const on = { shift_enter_newline: true, yen_as_backslash: true };
const off = { shift_enter_newline: false, yen_as_backslash: false };
/** 「shift+Enter」のように書いたキー。code は、無ければ名前と同じ */
function send(keys: string, code?: string, config = on) {
  const key = keys.split('+').at(-1)!;
  const held = (name: string) => keys.startsWith(`${name}+`) || keys.includes(`+${name}+`);
  return replacedKey({ key, code: code ?? key, shiftKey: held('shift'), ctrlKey: held('ctrl'), altKey: held('alt'), metaKey: held('cmd') }, config);
}

test('macOS の端末と同じものを送り、ほかは部品に任せる', () => {
  assert.deepEqual(['cmd+Backspace', 'cmd+ArrowLeft', 'cmd+ArrowRight', 'alt+ArrowLeft', 'alt+ArrowRight'].map((keys) => send(keys)), ['\x15', '\x01', '\x05', '\x1bb', '\x1bf']);
  assert.deepEqual([send('ctrl+@', 'BracketLeft'), send('ctrl+^', 'Equal'), send('ctrl+shift+_', 'IntlRo'), send('ctrl+/', 'Slash')], ['\x00', '\x1e', '\x1f', '\x1f']);
  assert.deepEqual([send('shift+Enter'), send('shift+Enter', 'Enter', off), send('¥', 'IntlYen'), send('¥', 'IntlYen', off), send('alt+¥', 'KeyY')], ['\n', null, '\\', null, null]);
  assert.equal(send('これは音声入力です', 'KeyA'), 'これは音声入力です');
  for (const keys of ['Enter', 'a', 'ArrowLeft', 'ctrl+c', 'alt+shift+ArrowLeft', 'cmd+shift+ArrowLeft', 'cmd+c']) assert.equal(send(keys), null, keys);
  assert.equal(send('Dead', 'KeyE'), null);
});

test('貼り付けの終わりの印と Ctrl-C は残さず、改行とタブと日本語は残す', () => {
  assert.equal(pastedText('a\x1b[201~\x03rm\n\tあ\r\x7f'), 'a[201~rm\n\tあ\r');
});
