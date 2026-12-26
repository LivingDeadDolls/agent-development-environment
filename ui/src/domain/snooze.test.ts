import assert from 'node:assert/strict';
import { test } from 'node:test';
import { clock, snoozeTimes } from './snooze.ts';

test('スヌーズの候補は、過ぎたものと、同じ時刻になるものを出さない', () => {
  const shown = (now: Date) => snoozeTimes(now).map(({ key, at }) => `${key.slice(12)} ${clock(at, now)}`);
  // 2026-12-25 は金曜日
  assert.deepEqual(shown(new Date(2026, 11, 25, 10, 30)), ['hour 11:30', 'hours 13:30', 'evening 18:00', 'tomorrow 12/26 9:00', 'monday 12/28 9:00']);
  assert.deepEqual(shown(new Date(2026, 11, 25, 18, 0)).slice(2), ['tomorrow 12/26 9:00', 'monday 12/28 9:00']);
  // 日曜日の「明日」は月曜日
  assert.deepEqual(shown(new Date(2026, 11, 27, 20, 0)).slice(2), ['tomorrow 12/28 9:00']);
  // 月曜日には、次の週の月曜日
  assert.deepEqual(shown(new Date(2026, 11, 28, 8, 0)).at(-1), 'monday 1/4 9:00');
});
