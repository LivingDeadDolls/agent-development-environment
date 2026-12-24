import { nameOf, type Label } from '../domain/layout.ts';
import type { Translate } from '../domain/translate.ts';

/** ターミナルの名前。動いているコマンドの題か名前、無ければ「Terminal」 */
export function terminalTitle(t: Translate, label: Label): string {
  const [name, { number }] = [nameOf(label), label];
  return name ? t('tab-command', { command: name, number }) : t('tab-terminal', { number });
}
