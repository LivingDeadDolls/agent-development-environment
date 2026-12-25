/** 単位と、その長さ（秒）。大きいものから */
const UNITS: [unit: Intl.RelativeTimeFormatUnit, seconds: number][] = [['year', 31_536_000], ['month', 2_592_000], ['day', 86_400], ['hour', 3_600], ['minute', 60]];

/** 「3 日前」のような文。seconds は、1970 年からの秒。言い方は、画面の言語に合わせる。 */
export function ago(seconds: number, now = Date.now() / 1000): string {
  const past = Math.max(0, now - seconds);
  const [unit, size] = UNITS.find(([, size]) => past >= size) ?? UNITS.at(-1)!;
  return new Intl.RelativeTimeFormat(globalThis.document?.documentElement.lang || undefined, { numeric: 'auto' }).format(-Math.floor(past / size), unit);
}
