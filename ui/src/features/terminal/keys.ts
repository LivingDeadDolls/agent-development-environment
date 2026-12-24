import type { Terminal } from '@xterm/xterm';
import type { TerminalConfig } from '../../domain/config.ts';
import { kittyKey } from '../../domain/kitty-keys.ts';

/** 積める頼みの数。越えたら、古いものから捨てる（crates/terminal/src/settings.rs と同じ） */
const MOST = 16;

/**
 * 中のプログラムが頼んだ、キーの送り方（kitty の形）を覚え、その形にする。頼まれていなければ、いつも null を返す。
 * xterm.js のもの（vtExtensions.kittyKeyboard）は使わない。日本語の配列・変換・⌘ の付くキー・テンキーの扱いが合わない。
 */
export function installKeys(term: Terminal): (event: KeyboardEvent, config: TerminalConfig) => string | null {
  /** 積まれた頼み。最後のものが今の頼み。ふつうの画面と全画面で、別々に積む */
  const stacks = { normal: [] as number[], alternate: [] as number[] };
  const now = () => stacks[term.buffer.active.type];
  const flags = () => now().at(-1) ?? 0;
  const on = (prefix: string, act: (first: number, second: number) => void) =>
    term.parser.registerCsiHandler({ prefix, final: 'u' }, ([first = 0, second = 0]) => {
      act(Number(first), Number(second));
      return true;
    });
  on('>', (asked) => {
    now().push(asked);
    if (now().length > MOST) now().shift();
  });
  on('<', (count) => now().splice(-Math.max(count, 1)));
  on('=', (asked, how) => {
    const before = now().pop() ?? 0;
    now().push(how === 2 ? before | asked : how === 3 ? before & ~asked : asked);
  });
  on('?', () => term.input(`\x1b[?${flags()}u`, false));
  // 端末の初期化
  term.parser.registerEscHandler({ final: 'c' }, () => {
    stacks.normal = [];
    stacks.alternate = [];
    return false;
  });

  /** 押したことを送ったキー（場所）。日本語の変換に使ったキーや、ここに来る前に押したキーは、離したことも送らない */
  const pressed = new Set<string>();
  return (event, config) => {
    const { type, code, key } = event;
    if (type === 'keyup' && !pressed.delete(code)) return null;
    if (!flags() || type === 'keypress') return null;
    // 遡るキー。全画面のプログラムには、遡れる行が無いので送る
    if (event.shiftKey && key.startsWith('Page') && term.buffer.active.type === 'normal') return null;
    if (type === 'keydown' && key !== 'Dead') pressed.add(code);
    return kittyKey(event, flags(), config);
  };
}
