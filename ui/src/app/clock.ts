/** 画面の言語。描く場面の試験では、まだ決まっていない */
export const locale = () => globalThis.document?.documentElement.lang || undefined;

/** 時刻（UNIX 秒）の、短い書き方。今日でなければ、日付も付ける。 */
export function clock(at: number, now = new Date()): string {
  const date = new Date(at * 1000);
  const today = date.toDateString() === now.toDateString();
  return new Intl.DateTimeFormat(locale(), { ...(today ? {} : { month: 'numeric', day: 'numeric' }), hour: 'numeric', minute: '2-digit' }).format(date);
}
