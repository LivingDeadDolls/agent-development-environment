/** 打ち込むパス。シェルが特別に扱う文字の前に \ を付ける（macOS のターミナルに落としたときと同じ形）。 */
export function shellPath(path: string): string {
  return path.replace(/[^\w@%+=:,./\u0080-\uffff-]/g, '\\$&');
}

/** 落とされたファイルを打ち込む形。制御文字の入った名前は、打つと実行されうるので除く。 */
export function droppedText(paths: string[]): string {
  return paths
    .filter((path) => !/[\x00-\x1f\x7f-\x9f]/.test(path))
    .map((path) => `${shellPath(path)} `)
    .join('');
}
