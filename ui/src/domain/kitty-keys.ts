import type { TerminalConfig } from './config.ts';

/**
 * 中のプログラムが頼む、キーの送り方（kitty keyboard protocol。<https://sw.kovidgoyal.net/kitty/keyboard-protocol/>）。
 * 頼みは足し合わせの数で届く。1（紛らわしいキーを見分けられる形にする）は、ほかのどれを頼まれても行う。
 */
const EVENTS = 2;
const ALTERNATES = 4;
const ALL = 8;
const TEXT = 16;

type Key = Pick<KeyboardEvent, 'type' | 'key' | 'code' | 'keyCode' | 'repeat' | 'shiftKey' | 'ctrlKey' | 'altKey'>;

/** `ESC [ 1 ; 修飾キー 文字` で送るもの */
const LETTERS: Record<string, string> = { ArrowUp: 'A', ArrowDown: 'B', ArrowRight: 'C', ArrowLeft: 'D', End: 'F', Home: 'H', F1: 'P', F2: 'Q', F4: 'S' };
/** `ESC [ 番号 ; 修飾キー ~` で送るもの */
const NUMBERS: Record<string, number> = { Insert: 2, Delete: 3, PageUp: 5, PageDown: 6, F3: 13, F5: 15, F6: 17, F7: 18, F8: 19, F9: 20, F10: 21, F11: 23, F12: 24 };
/** `ESC [ 番号 ; 修飾キー u` で送るもの。ほかは、文字の番号で送る */
const CODES: Record<string, number> = { Escape: 27, Enter: 13, Tab: 9, Backspace: 127 };
/** 修飾キーそのもの（キーの場所で見分ける） */
const MODIFIERS: Record<string, number> = { CapsLock: 57358, ShiftLeft: 57441, ControlLeft: 57442, AltLeft: 57443, ShiftRight: 57447, ControlRight: 57448, AltRight: 57449 };

/** ⇧ で変わる記号の、キーの場所と打った文字 → ⇧ を押さないときの文字。ブラウザは、それを教えてくれない */
const SHIFTED: Record<string, string> = {
  // 英語の配列
  'Backquote~': '`',
  Minus_: '-',
  'Equal+': '=',
  'BracketLeft{': '[',
  'BracketRight}': ']',
  'Backslash|': '\\',
  'Semicolon:': ';',
  'Quote"': "'",
  'Comma<': ',',
  'Period>': '.',
  'Slash?': '/',
  // 日本語の配列で違うもの
  'Minus=': '-',
  'Equal~': '^',
  'IntlYen|': '¥',
  'BracketLeft`': '@',
  'BracketRight{': '[',
  'Semicolon+': ';',
  'Quote*': ':',
  'Backslash}': ']',
};

/** ⇧ も Option も押さずに打ったときの文字。 */
function unshifted({ key, code, keyCode, shiftKey, altKey }: Key): string | undefined {
  // 英字の番号は、配列に合わせて届く（Option で別の文字になるときや、かな入力でも同じ）
  if (keyCode >= 65 && keyCode <= 90) return String.fromCharCode(keyCode).toLowerCase();
  if ((shiftKey || altKey) && /^Digit\d$/.test(code)) return code.at(-1);
  const known = SHIFTED[code + key];
  if (known) return known;
  const letter = [...key].length === 1 ? key.toLowerCase() : undefined;
  if (letter && (!altKey || /[ -~]/.test(letter))) return letter;
  // Option で別の文字になった記号。どの配列かは分からないので、英語の配列とみなす
  return Object.entries(SHIFTED).find(([at]) => at.slice(0, -1) === code)?.[1] ?? letter;
}

/**
 * 頼まれた形（flags）で送るもの。今までどおりに送るキーなら null。
 * Option と一緒に打った文字は、Option を Alt として使う設定でなければ、その文字のまま送る。
 */
export function kittyKey(event: Key, flags: number, config: Pick<TerminalConfig, 'option_as_alt' | 'yen_as_backslash'>): string | null {
  const { key, code, shiftKey, ctrlKey, altKey } = event;
  const all = (flags & ALL) > 0;
  const kind = event.type === 'keyup' ? 3 : event.repeat ? 2 : 1;
  const release = kind === 3;
  if (release && !(flags & EVENTS)) return null;
  /** 押している修飾キー。無ければ 1 */
  const held = 1 + Number(shiftKey) + 2 * Number(altKey) + 4 * Number(ctrlKey);
  const how = `${held > 1 || (flags & EVENTS && kind > 1) ? held : ''}${flags & EVENTS && kind > 1 ? `:${kind}` : ''}`;
  const after = how && `;${how}`;

  if (LETTERS[key]) return `\x1b[${after && `1${after}`}${LETTERS[key]}`;
  if (NUMBERS[key]) return `\x1b[${NUMBERS[key]}${after}~`;
  if (CODES[key]) {
    // Enter・Tab・Backspace は、ただ打ったときは今までどおり（頼みを戻さずに終わったプログラムの後でも、シェルを使えるように）
    const usual = key !== 'Escape' && !all && (held === 1 || release);
    return usual ? null : `\x1b[${CODES[key]}${after}u`;
  }
  if (MODIFIERS[code]) return all ? `\x1b[${MODIFIERS[code]}${after}u` : null;
  if (key !== 'Dead' && [...key].length !== 1) return null;
  if (altKey && !ctrlKey && !config.option_as_alt) return null;
  if (!all && !release && held <= 2) return null;
  const base = unshifted(event);
  if (!base) return null;
  const plain = base === '¥' && config.yen_as_backslash ? '\\' : base;
  const number = (text: string) => text.codePointAt(0);
  // Option で別の文字になっていると、⇧ だけのときの文字は、英字しか分からない
  const upper = altKey ? (/^[a-z]$/.test(plain) ? plain.toUpperCase() : plain) : key;
  const shifted = flags & ALTERNATES && shiftKey && upper !== plain && upper !== 'Dead' ? `:${number(upper)}` : '';
  const text = flags & TEXT && all && !release && !ctrlKey && !altKey ? `;${number(key)}` : '';
  return `\x1b[${number(plain)}${shifted}${text ? `;${how}${text}` : after}u`;
}
