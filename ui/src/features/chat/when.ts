/** 時刻（UNIX 秒）を、短く表す。今日のものなら、時刻だけ。 */
export function when(seconds: number): string {
  const at = new Date(seconds * 1000);
  const today = at.toDateString() === new Date().toDateString();
  return at.toLocaleString(document.documentElement.lang || undefined, { ...(!today && { month: 'short', day: 'numeric' }), hour: 'numeric', minute: '2-digit' });
}
