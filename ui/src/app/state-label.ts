import type { Translate } from '../domain/translate.ts';

/** 標準の状態（crates/app-core/src/tidy.rs の STATES と同じ） */
const STATES = ['todo', 'in-progress', 'in-review', 'done'] as const;

/** 選べる状態の名前。own は、設定で決めたもの（空なら、標準のもの） */
export const statesOf = (own: string[]): readonly string[] => (own.length ? own : STATES);

/** 状態の、画面での呼び方。利用者が決めた名前は、そのまま。 */
export const stateLabel = (t: Translate, state: string): string =>
  ({ todo: t('task-state-todo'), 'in-progress': t('task-state-in-progress'), 'in-review': t('task-state-in-review'), done: t('task-state-done') })[state] ?? state;
