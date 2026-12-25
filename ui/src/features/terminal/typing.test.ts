import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';
import { installTyping } from './typing.ts';

/** 入力欄と、そこで起きたことを受け取る端末のふり。出来事は、外側（host）が先に受け取り、止めなければ入力欄に届く。 */
function terminal(signal = new AbortController().signal) {
  const [host, textarea] = [new EventTarget(), Object.assign(new EventTarget(), { value: '', selectionStart: 0, selectionEnd: 0 })];
  const helper = { _isComposing: false, _isSendingComposition: false, _handleAnyTextareaChanges: () => {} };
  textarea.addEventListener('compositionstart', () => (helper._isComposing = true));
  textarea.addEventListener('compositionend', () => Object.assign(helper, { _isComposing: false, _isSendingComposition: true }));
  const sent: string[] = [];
  installTyping({ textarea, input: (text: string) => sent.push(text), _core: { _compositionHelper: helper } } as never, host as never, signal);
  const fire = (type: string, props = {}) => {
    const event = Object.defineProperty(Object.assign(new Event(type), props), 'target', { value: textarea });
    host.dispatchEvent(event);
    if (!event.cancelBubble) textarea.dispatchEvent(event);
  };
  /** 入力欄の中身を変えて、知らせる。カーソルは末尾 */
  const change = (value: string, inputType: string, data: string | null = null) => {
    fire('beforeinput');
    Object.assign(textarea, { value, selectionStart: value.length, selectionEnd: value.length });
    fire('input', { inputType, data });
  };
  const compose = (text: string) => {
    fire('compositionstart');
    fire('compositionupdate', { data: text });
    change(textarea.value + text, 'insertCompositionText', text);
    fire('compositionend', { data: text });
  };
  return { fire, change, compose, taken: () => sent.splice(0) };
}

test('確定した文字を、続けて確定しても 1 回ずつ送る', () => {
  const { fire, compose, taken } = terminal();
  compose('日本');
  compose('語');
  assert.deepEqual(taken(), ['日本', '語']);
  // 始まりの無い終わり
  fire('compositionend', { data: '語' });
  assert.deepEqual(taken(), []);
});

test('変換の途中で画面ごと片付けられたら、そこまでの文字を送る', () => {
  const closing = new AbortController();
  const { fire, compose, taken } = terminal(closing.signal);
  compose('日本');
  fire('compositionstart');
  fire('compositionupdate', { data: 'ご' });
  closing.abort();
  assert.deepEqual(taken(), ['日本', 'ご']);
});

test('変換せずに入った文字は、keypress で送った分を除いて送る', () => {
  const { fire, change, taken } = terminal();
  fire('keydown');
  fire('keypress', { charCode: 97 });
  change('a', 'insertText', 'a');
  assert.deepEqual(taken(), []);
  change('a。', 'insertText', '。');
  // 種類の無いものは、音声入力
  change('a。はい', '');
  change('a。は', 'deleteContentBackward');
  assert.deepEqual(taken(), ['。', 'はい', '\x7f']);
});

test('韓国語の組み上げは、変わった文字だけを打ち直す', () => {
  const { change, taken } = terminal();
  change('가ㄴ', 'insertText', '가ㄴ');
  change('가나', 'insertReplacementText', '나');
  assert.deepEqual(taken(), ['가ㄴ', '\x7f나']);
});

test('差し替えている xterm.js の内部の名前が、今の版にある', () => {
  const lib = (name: string) => readFileSync(new URL(`../../../node_modules/@xterm/${name}`, import.meta.url), 'utf8');
  for (const name of ['_compositionHelper', '_isComposing', '_isSendingComposition', '_handleAnyTextareaChanges', '_viewport', '_sync', 'scrollToLine', 'unicodeService', '_bufferService', '_inputHandler']) assert.match(lib('xterm/lib/xterm.mjs'), new RegExp(`\\b${name}\\b`));
  for (const name of ['_handlers', '_createBitmap', '_decompress', '_decompressZlib']) assert.match(lib('addon-image/lib/addon-image.mjs'), new RegExp(`\\b${name}\\b`));
  for (const name of ['_renderer', '_charAtlas', '_tmpCanvas', '_gl', '_rectangleRenderer', '_updateRectangle']) assert.match(lib('addon-webgl/lib/addon-webgl.mjs'), new RegExp(`\\b${name}\\b`));
});
