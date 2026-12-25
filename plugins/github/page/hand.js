// エージェントに渡す文を作る。PR や Issue の文は、知らない人が書いたもの。指示と取り違えないように、いつも引用にする
import { clean } from './base.js';

/** 引用にする長さの上限（文字）。長い本文で、指示が埋もれないように */
const MOST = 12000;

/** 各行の頭に「> 」を付ける。見えない文字は除く。区切りの文字（改行のほか、行と段落の区切り）で、引用から抜けられないように、行に分けてから付ける */
export function quoted(text) {
  const whole = clean(text ?? '').replace(/[\x00-\x08\x0b-\x1f\x7f-\x9f]/g, (letter) => (letter === '\r' ? '' : ' ')).trim();
  const short = whole.length > MOST ? `${whole.slice(0, MOST)}\n…` : whole;
  return short
    .split(/[\n\u2028\u2029]/)
    .map((line) => `> ${line}`.trimEnd())
    .join('\n');
}
