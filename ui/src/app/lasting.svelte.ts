/**
 * 画面の部品の中で作っても、部品が消えた後まで使える形で作る。
 * Svelte の $derived は、作ったときの部品が消えると、最後の値のまま変わらなくなる（パネルを開き直すと、一覧が止まる）。
 */
export function lasting<T>(make: () => T): T {
  const made: T[] = [];
  $effect.root(() => void made.push(make()));
  // サーバーで描くとき（試験）は、$effect.root の中が動かない
  return made[0] ?? make();
}
