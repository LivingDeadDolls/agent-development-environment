import type { Status } from '../../domain/layout.ts';
import type { Translate } from '../../domain/translate.ts';

/** プログラムの状態の、画面での呼び方。 */
export const statusLabel = (t: Translate, status: Status): string => ({ working: t('tab-working'), blocked: t('tab-blocked'), done: t('tab-done'), error: t('tab-error') })[status];
