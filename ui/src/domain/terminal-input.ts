import type { TerminalConfig } from './config.ts';

type Key = Pick<KeyboardEvent, 'key' | 'code' | 'shiftKey' | 'ctrlKey' | 'altKey' | 'metaKey'>;

/** 端末の部品（xterm.js）とは違うものを送るキーなら、その文字。変換中のキーは渡さない。 */
export function replacedKey({ key, code, shiftKey, ctrlKey, altKey, metaKey }: Key, config: Pick<TerminalConfig, 'shift_enter_newline' | 'yen_as_backslash'>): string | null {
  // 行頭まで消す・行頭・行末。ほかの端末と同じ
  if (metaKey) return shiftKey || ctrlKey || altKey ? null : ({ Backspace: '\x15', ArrowLeft: '\x01', ArrowRight: '\x05' }[key] ?? null);
  // 単語の移動。macOS の端末の決まりで、シェルはこれだけを受け付ける
  if (altKey) return ctrlKey || shiftKey ? null : ({ ArrowLeft: '\x1bb', ArrowRight: '\x1bf' }[key] ?? null);
  // 部品はキーの場所で決めるので、日本語配列では届かない
  if (ctrlKey) return { '@': '\x00', '^': '\x1e', _: '\x1f', '/': '\x1f' }[key] ?? null;
  // 改行（LF）。エージェントの入力欄では、送信せずに改行になる。シェルでは Enter と同じ
  if (key === 'Enter' && shiftKey && config.shift_enter_newline) return '\n';
  // 日本語配列の ¥ のキー。英語配列の Option+Y の ¥ は変えない
  if (key === '¥' && code === 'IntlYen' && config.yen_as_backslash) return '\\';
  // 1 回のキーに、何文字も入れて送る道具がある（音声入力など）。部品は、先頭の 1 文字だけを送る
  if (key.length > 1 && key !== 'Dead' && /^(Key|Digit|Space)/.test(code)) return key;
  return null;
}

/**
 * 貼り付ける文字。タブと改行のほかの制御文字は除く。ESC は「貼り付けの終わり」の印（ESC [ 201 ~）を作れ、
 * Ctrl-C は zsh の貼り付けを打ち切る。どちらも、その続きが打ったものとして実行される。
 */
export const pastedText = (text: string): string => text.replace(/[\x00-\x08\x0b\x0c\x0e-\x1f\x7f]/g, '');
