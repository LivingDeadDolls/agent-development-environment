/** 画面の言語。描く場面の試験では、まだ決まっていない */
export const locale = () => globalThis.document?.documentElement.lang || undefined;

/** since から now まで（どちらも UNIX 秒）の、短い書き方。1 分に満たなければ null。 */
export function elapsed(since: number, now: number): string | null {
  const minutes = Math.floor((now - since) / 60);
  if (minutes < 1) return null;
  const [unit, count] = minutes < 60 ? (['minute', minutes] as const) : minutes < 60 * 24 ? (['hour', minutes / 60] as const) : (['day', minutes / 60 / 24] as const);
  return new Intl.NumberFormat(locale(), { style: 'unit', unit, unitDisplay: 'narrow' }).format(Math.floor(count));
}

/** 時刻（UNIX 秒）の、短い書き方。今日でなければ、日付も付ける。 */
export function clock(at: number, now = new Date()): string {
  const date = new Date(at * 1000);
  const today = date.toDateString() === now.toDateString();
  return new Intl.DateTimeFormat(locale(), { ...(today ? {} : { month: 'numeric', day: 'numeric' }), hour: 'numeric', minute: '2-digit' }).format(date);
}
