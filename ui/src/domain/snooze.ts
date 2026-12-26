/** スヌーズの候補。at は、終わる時刻（UNIX 秒） */
export interface SnoozeTime {
  key: 'task-snooze-hour' | 'task-snooze-hours' | 'task-snooze-evening' | 'task-snooze-tomorrow' | 'task-snooze-monday';
  at: number;
}

const seconds = (date: Date) => Math.floor(date.getTime() / 1000);
const HOUR = 60 * 60;

/** 今から選べる候補。もう過ぎたものと、上と同じ時刻になるものは出さない。 */
export function snoozeTimes(now: Date): SnoozeTime[] {
  /** 今日から days 日後の、その時（この Mac の時刻） */
  const at = (days: number, hour: number) => seconds(new Date(now.getFullYear(), now.getMonth(), now.getDate() + days, hour));
  const start = seconds(now);
  const all: SnoozeTime[] = [
    { key: 'task-snooze-hour', at: start + HOUR },
    { key: 'task-snooze-hours', at: start + 3 * HOUR },
    { key: 'task-snooze-evening', at: at(0, 18) },
    { key: 'task-snooze-tomorrow', at: at(1, 9) },
    { key: 'task-snooze-monday', at: at(((7 - now.getDay()) % 7) + 1, 9) },
  ];
  return all.filter((one, i) => one.at > start && all.findIndex((other) => other.at === one.at) === i);
}

/** 終わる時刻の見せ方。今日なら時刻だけ */
export function clock(at: number, now: Date): string {
  const date = new Date(at * 1000);
  const two = (part: number) => String(part).padStart(2, '0');
  const time = `${date.getHours()}:${two(date.getMinutes())}`;
  return date.toDateString() === now.toDateString() ? time : `${date.getMonth() + 1}/${date.getDate()} ${time}`;
}
