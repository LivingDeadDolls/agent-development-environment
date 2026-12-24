import type { Terminal } from '@xterm/xterm';

/** xterm.js の、変換した文字を送る所。 */
interface CompositionHelper {
  _isComposing: boolean;
  /** 確定した文字を、この後すぐ送る */
  _isSendingComposition: boolean;
  /** 少し待って、入力欄の前後の差を送る */
  _handleAnyTextareaChanges(): void;
}

/**
 * 日本語入力などで打った文字が、消えたり重なったりしないようにする。xterm.js は、少し待ってから入力欄を読んで送るので、
 * 速く打つと数え間違え、別の所へ移ると、空にした後の入力欄を読む。どれも、待たずに送る。
 * shortcut: https://github.com/xtermjs/xterm.js/issues/5887 と #6089・#6284・#6325 が直った版にしたら消す
 */
export function installTyping(term: Terminal, host: HTMLElement, signal: AbortSignal): void {
  const textarea = term.textarea!;
  const { _compositionHelper: helper } = (term as unknown as { _core: { _compositionHelper: CompositionHelper } })._core;
  helper._handleAnyTextareaChanges = () => {};
  /** 変換中の文字。変換していなければ null */
  let composing: string | null = null;
  /** keypress で送った文字。input でも、もう一度届く */
  let pressed = '';
  /** 変わる前の入力欄と、カーソルの位置 */
  let before = { value: '', at: 0 };
  // xterm.js より先に受け取る
  const early = { capture: true, signal };

  host.addEventListener('keydown', () => (pressed = ''), early);
  host.addEventListener('keypress', ({ charCode }) => (pressed = String.fromCharCode(charCode)), early);
  host.addEventListener('keyup', () => (pressed = ''), early);
  host.addEventListener('beforeinput', () => (before = { value: textarea.value, at: textarea.selectionStart }), early);
  host.addEventListener('compositionstart', () => (composing = ''), early);
  host.addEventListener('compositionupdate', ({ data }) => (composing = data), early);
  host.addEventListener(
    'compositionend',
    (event) => {
      // 始まりの無い終わりが届くことがある。渡すと、前に確定した文字をもう一度送る
      if (composing === null) event.stopPropagation();
      composing = null;
    },
    early,
  );
  // こちらは、xterm.js が受け取った後に届く
  textarea.addEventListener(
    'compositionend',
    // 入力欄からは読まない。文節を選んでいる途中や、カーソルを動かした後は、どこまでが変換したものか分からない
    ({ data }) => {
      if (!helper._isSendingComposition) return;
      helper._isSendingComposition = false;
      if (data) term.input(data);
    },
    { signal },
  );
  // 変換の途中で、画面ごと片付けられた（タブを押して移ったときなど）。終わりは、もう届かない
  signal.addEventListener('abort', () => composing && term.input(composing));

  /** 変換せずに入った文字を送る */
  const typed = (event: InputEvent) => {
    const { data, inputType, isComposing } = event;
    if (event.target !== textarea || isComposing || helper._isComposing) return;
    if (inputType === 'deleteContentBackward') term.input('\x7f');
    if (inputType === 'insertText' && data) {
      event.stopPropagation();
      // 1 つのキーで 2 文字以上が入る配列では、keypress は先頭だけを送る
      const rest = data.startsWith(pressed) ? data.slice(pressed.length) : data;
      if (rest) term.input(rest);
      pressed = '';
    }
    // 種類の無いものは、音声入力の、言い換えの候補が付いた文字
    const spoken = inputType ? '' : textarea.value.slice(before.at, textarea.selectionEnd);
    if (spoken) term.input(spoken);
    // 韓国語は、打つたびに、前の文字を組み上げたものに置き換える
    if (inputType === 'insertReplacementText') {
      const [old, now] = [[...before.value], [...textarea.value]];
      const same = old.findIndex((letter, i) => letter !== now[i]);
      const kept = same < 0 ? old.length : same;
      term.input('\x7f'.repeat(old.length - kept) + now.slice(kept).join(''));
    }
  };
  host.addEventListener('input', (event) => typed(event as InputEvent), early);
}
