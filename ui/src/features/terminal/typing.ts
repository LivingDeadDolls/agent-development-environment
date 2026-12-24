import type { Terminal } from '@xterm/xterm';

/** xterm.js の、変換した文字を送る所。 */
interface CompositionHelper {
  _isComposing: boolean;
  /** 確定した文字を、この後すぐ送る */
  _isSendingComposition: boolean;
  /** 入力欄の中で、変換が始まった位置 */
  _compositionPosition: { start: number };
  /** 少し待って、入力欄の前後の差を送る */
  _handleAnyTextareaChanges(): void;
}

/** 変換の途中でも押すキー（CapsLock・Shift・Control・Option）と、入力メソッドが受け取ったキー（229） */
const LEFT_TO_IME = [16, 17, 18, 20, 229];

/**
 * 日本語入力で打った文字が、消えたり重なったりしないようにする。xterm.js は、少し待ってから入力欄の前後の差を送るので、
 * 速く打つと数え間違える。
 * shortcut: https://github.com/xtermjs/xterm.js/issues/5887 と #6089・#6325 が直った版にしたら消す
 */
export function installTyping(term: Terminal, host: HTMLElement, signal: AbortSignal): void {
  const textarea = term.textarea!;
  const { _compositionHelper: helper } = (term as unknown as { _core: { _compositionHelper: CompositionHelper } })._core;
  helper._handleAnyTextareaChanges = () => {};
  let composing = false;
  /** 打った文字を、keypress で送った。同じ文字が input でも届く */
  let pressed = false;
  // xterm.js より先に受け取る
  const early = { capture: true, signal };

  /** 確定して、まだ送っていない文字を、今送る。待っている間に次が来ると、xterm.js は片方を落とす */
  const flush = () => {
    if (!helper._isSendingComposition) return;
    helper._isSendingComposition = false;
    const text = textarea.value.slice(helper._compositionPosition.start);
    if (text) term.input(text);
  };
  host.addEventListener(
    'keydown',
    ({ keyCode }) => {
      pressed = false;
      if (!LEFT_TO_IME.includes(keyCode)) flush();
    },
    early,
  );
  host.addEventListener('keypress', () => (pressed = true), early);
  host.addEventListener('keyup', () => (pressed = false), early);
  host.addEventListener(
    'compositionstart',
    () => {
      composing = true;
      flush();
    },
    early,
  );
  host.addEventListener(
    'compositionend',
    (event) => {
      // 始まりの無い終わりが届くことがある。渡すと、前に確定した文字をもう一度送る
      if (!composing) event.stopPropagation();
      composing = false;
    },
    early,
  );
  host.addEventListener(
    'input',
    (event) => {
      const { data, inputType, isComposing } = event as InputEvent;
      if (event.target !== textarea || isComposing || helper._isComposing || pressed) return;
      if (inputType === 'deleteContentBackward') return term.input('\x7f');
      if (inputType !== 'insertText' || !data) return;
      event.stopPropagation();
      // 入った文字だけを除く。残すと、確定した文字を送るときに、一緒にもう一度送る
      const { value, selectionStart: end } = textarea;
      if (value.slice(0, end).endsWith(data)) textarea.value = value.slice(0, end - data.length) + value.slice(end);
      flush();
      term.input(data);
    },
    early,
  );
}
