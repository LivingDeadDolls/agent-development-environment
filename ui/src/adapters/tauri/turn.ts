let last = 0;

/**
 * 頼んだ順に増える番号。頼みは順に届くとは限らないので、core が、新しいほうを見分けるのに使う。
 * 画面を読み込み直しても、前より大きくなるように、時刻から始める（Channel の番号は乱数で、順に増えない）。
 */
export const nextTurn = (): number => (last = Math.max(last + 1, Date.now()));
