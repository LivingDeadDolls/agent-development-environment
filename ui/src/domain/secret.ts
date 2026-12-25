/** よく使われるサービスの、鍵の決まった形。似た文字（ハッシュや ID）に当たらないように、形のはっきりしたものだけを見る */
const SHAPES = [
  /-----BEGIN [A-Z ]*PRIVATE KEY-----[\s\S]+?-----END [A-Z ]*PRIVATE KEY-----/,
  /\bsk-[A-Za-z0-9_-]{24,}/,
  /\b[sr]k_(?:live|test)_[A-Za-z0-9]{20,}/,
  /\bgh[pousr]_[A-Za-z0-9]{36,}/,
  /\bgithub_pat_[A-Za-z0-9_]{50,}/,
  /\bglpat-[A-Za-z0-9_-]{20,}/,
  /\bxox[abeprs]-[A-Za-z0-9-]{20,}/,
  /\bAIza[A-Za-z0-9_-]{35}/,
  /\bnpm_[A-Za-z0-9]{36}/,
  // AWS の秘密鍵は、文字だけでは見分けられないので、名前で見る
  /(?<=aws_secret_access_key["']?\s*[=:]\s*["']?)[A-Za-z0-9/+]{40}\b/i,
];
const ANY = new RegExp(SHAPES.map(({ source }) => `(?:${source})`).join('|'), 'gi');

/** 短いか、ふつうの言葉と見分けられず、会話に出ても伏せられない値（決まりは crates/chat/src/hidden.rs と同じ） */
export const isPlain = (value: string): boolean => /^(?:.{1,5}|[a-z]{6,11})$/s.test(value.trim());

export interface Found {
  name: string;
  value: string;
}

/** 貼り付ける文の中の鍵を、名前に置き換える。前に `OPENAI_API_KEY=` のように書いてあれば、その名前を使う。first は、名前の無いものに付ける番号。鍵が無ければ、found は空。 */
export function guard(text: string, first: number): { text: string; found: Found[] } {
  const found: Found[] = [];
  const names = new Map<string, string>();
  const replaced = text.replace(ANY, (value, ...rest) => {
    const at = rest.find((one) => typeof one === 'number') as number;
    const written = /([A-Za-z][A-Za-z0-9_]{2,63})["']?\s*[=:]\s*["']?$/.exec(text.slice(Math.max(0, at - 100), at))?.[1];
    // 同じ値が何度も出てきたら、同じ名前
    const name = names.get(value) ?? written ?? `SECRET_${first + found.length}`;
    if (!names.has(value)) found.push({ name, value });
    names.set(value, name);
    return written === name ? `«${name}»` : name;
  });
  return { text: replaced, found };
}
