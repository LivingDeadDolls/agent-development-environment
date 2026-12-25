import type { Terminal } from '@xterm/xterm';

/**
 * 合字になりうる、記号の並び。`www` は、この字の合字を持つ書体（Fira Code など）が多い。
 * 長い罫線は、8 文字ずつに分ける。つなげたものは 1 枚の絵になり、長いと、WebGL が 1 GB の絵を作って、秒単位で固まる
 */
const RUNS = /[!#$%&*+\-./:;<=>?@\\^_|~]{2,8}|www/g;
/** 書体が合字を持つかを試す並び。どれか 1 つでも、続けて描くと形が変われば、持っている */
const SAMPLES = ['=>', '!=', '->', '==='];

/** 続けて描いたときと、1 文字ずつ描いたときで、絵が違うか。書体の一覧を持たなくても、どの書体でも分かる。 */
function changes(font: string): boolean {
  const context = new OffscreenCanvas(200, 40).getContext('2d', { willReadFrequently: true })!;
  context.font = font;
  const drawn = (draw: () => void) => {
    context.clearRect(0, 0, 200, 40);
    draw();
    return context.getImageData(0, 0, 200, 40).data;
  };
  const { width } = context.measureText('=');
  return SAMPLES.some((text) => {
    const whole = drawn(() => context.fillText(text, 5, 30));
    const apart = drawn(() => [...text].forEach((letter, i) => context.fillText(letter, 5 + i * width, 30)));
    return whole.some((value, i) => Math.abs(value - apart[i]!) > 64);
  });
}

/** 合字のある書体なら、記号の並びをつなげて描く。返した口で外す。無い書体では何もしない（つなげると、描くのが遅くなる）。 */
export function installLigatures(term: Terminal): () => void {
  if (!changes(`20px ${term.options.fontFamily}`)) return () => {};
  const joiner = term.registerCharacterJoiner((text) => Array.from(text.matchAll(RUNS), ({ 0: run, index }) => [index, index + run.length]));
  return () => term.deregisterCharacterJoiner(joiner);
}
