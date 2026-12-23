import type { Label } from '../domain/layout.ts';
import type { Translate } from '../domain/translate.ts';

/** ターミナルの名前。動いているコマンドの名前か、無ければ「Terminal」 */
export const terminalTitle = (t: Translate, { number, command }: Label): string => (command ? t('tab-command', { command, number }) : t('tab-terminal', { number }));
