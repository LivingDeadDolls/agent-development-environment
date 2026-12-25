/** 1 行に書いた引数を、空白で分ける。空白の入ったものは、引用符で囲んで書く。 */
export const splitArguments = (text: string): string[] => (text.match(/(?:[^\s"']|"[^"]*"|'[^']*')+/g) ?? []).map((word) => word.replace(/"([^"]*)"|'([^']*)'/g, '$1$2'));

/** 引数を、`splitArguments` で同じものに戻る 1 行にする。 */
export const joinArguments = (all: string[]): string => all.map((one) => (/^[^\s"']+$/.test(one) ? one : one.includes('"') ? `'${one}'` : `"${one}"`)).join(' ');
