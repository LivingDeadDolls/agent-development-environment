import assert from 'node:assert/strict';
import { test } from 'node:test';
import { kittyKey } from './kitty-keys.ts';

const config = { option_as_alt: false, yen_as_backslash: true };
/** 押したキー。mods は S（⇧）・C（⌃）・A（⌥） */
const key = (key: string, code: string, mods = '', more = {}) => ({
  type: 'keydown',
  repeat: false,
  key,
  code,
  // 英字と数字のほかは、記号ごとの番号になる。ここでは、英字でなければ何でもよい
  keyCode: /^Key/.test(code) ? code.charCodeAt(3) : 222,
  shiftKey: mods.includes('S'),
  ctrlKey: mods.includes('C'),
  altKey: mods.includes('A'),
  ...more,
});
const sent = (event: ReturnType<typeof key>, flags = 1, more = {}) => kittyKey(event, flags, { ...config, ...more })?.replaceAll('\x1b', 'ESC') ?? null;

test('ふつうに打つ文字と、Enter・Tab・Backspace は、今までどおり', () => {
  for (const event of [key('a', 'KeyA'), key('A', 'KeyA', 'S'), key('@', 'BracketLeft'), key('1', 'Numpad1'), key('Enter', 'Enter'), key('Enter', 'NumpadEnter'), key('Tab', 'Tab'), key('Backspace', 'Backspace'), key('Shift', 'ShiftLeft', 'S'), key('å', 'KeyA', 'A'), key('こんにちは', 'KeyA')])
    assert.equal(sent(event, 7), null, event.key);
});

test('今までの形では見分けられない組み合わせを、別のものとして送る', () => {
  for (const [event, expected] of [
    [key('Enter', 'Enter', 'S'), 'ESC[13;2u'],
    [key('Enter', 'Enter', 'C'), 'ESC[13;5u'],
    [key('Enter', 'Enter', 'A'), 'ESC[13;3u'],
    [key('Tab', 'Tab', 'S'), 'ESC[9;2u'],
    [key('Backspace', 'Backspace', 'A'), 'ESC[127;3u'],
    [key('Escape', 'Escape'), 'ESC[27u'],
    [key('i', 'KeyI', 'C'), 'ESC[105;5u'],
    [key('C', 'KeyC', 'SC'), 'ESC[99;6u'],
    // かな入力でも、英字のキーとして届く
    [key('そ', 'KeyC', 'C'), 'ESC[99;5u'],
    [key('ArrowLeft', 'ArrowLeft'), 'ESC[D'],
    [key('ArrowLeft', 'ArrowLeft', 'A'), 'ESC[1;3D'],
    [key('Delete', 'Delete', 'C'), 'ESC[3;5~'],
    [key('F3', 'F3', 'S'), 'ESC[13;2~'],
  ] as const)
    assert.equal(sent(event), expected, expected);
});

test('⇧ で打つ記号は、英語の配列でも日本語の配列でも、⇧ の付かない文字の番号で送る', () => {
  for (const [event, expected] of [
    [key('_', 'Minus', 'SC'), 'ESC[45;6u'],
    [key('_', 'IntlRo', 'C'), 'ESC[95;5u'],
    [key('@', 'BracketLeft', 'C'), 'ESC[64;5u'],
    [key('`', 'BracketLeft', 'SC'), 'ESC[64;6u'],
    [key('+', 'Semicolon', 'SC'), 'ESC[59;6u'],
    [key('+', 'Equal', 'SC'), 'ESC[61;6u'],
    [key('"', 'Digit2', 'SC'), 'ESC[50;6u'],
    // ¥ のキーで \ を入力する設定
    [key('¥', 'IntlYen', 'C'), 'ESC[92;5u'],
  ] as const)
    assert.equal(sent(event), expected, expected);
});

test('Option を Alt として使う設定なら、文字に付けて送る', () => {
  const alt = { option_as_alt: true };
  assert.equal(sent(key('å', 'KeyA', 'A'), 1, alt), 'ESC[97;3u');
  // アクセントのキー（⌥E）と、別の記号になるキー
  assert.equal(sent(key('Dead', 'KeyE', 'A'), 1, alt), 'ESC[101;3u');
  assert.equal(sent(key('≥', 'Period', 'A'), 1, alt), 'ESC[46;3u');
  assert.equal(sent(key('™', 'Digit2', 'A'), 1, alt), 'ESC[50;3u');
  // ⇧ の付いた文字は、分かるもの（英字）だけ
  assert.equal(sent(key('Å', 'KeyA', 'SA'), 5, alt), 'ESC[97:65;4u');
  assert.equal(sent(key('€', 'Digit2', 'SA'), 5, alt), 'ESC[50;4u');
});

test('頼まれたら、離したことと繰り返し、⇧ の付いた文字、全部のキーも送る', () => {
  const up = { type: 'keyup' };
  const again = { repeat: true };
  for (const [event, flags, expected] of [
    [key('a', 'KeyA', '', up), 1, null],
    [key('a', 'KeyA', '', up), 3, 'ESC[97;1:3u'],
    [key('a', 'KeyA', '', again), 3, null],
    [key('ArrowUp', 'ArrowUp', '', again), 3, 'ESC[1;1:2A'],
    [key('ArrowUp', 'ArrowUp', '', again), 1, 'ESC[A'],
    [key('Escape', 'Escape', '', up), 3, 'ESC[27;1:3u'],
    // Enter を離したことは送らない
    [key('Enter', 'Enter', '', up), 3, null],
    [key('Enter', 'Enter', 'S', up), 3, null],
    [key('A', 'KeyA', 'SC'), 5, 'ESC[97:65;6u'],
    [key('a', 'KeyA'), 9, 'ESC[97u'],
    [key('A', 'KeyA', 'S'), 31, 'ESC[97:65;2;65u'],
    [key('a', 'KeyA'), 25, 'ESC[97;;97u'],
    [key('Enter', 'Enter'), 9, 'ESC[13u'],
    [key('Enter', 'Enter', '', up), 11, 'ESC[13;1:3u'],
    [key('Shift', 'ShiftLeft', 'S'), 9, 'ESC[57441;2u'],
  ] as const)
    assert.equal(sent(event, flags), expected, `${event.key} ${flags}`);
});
