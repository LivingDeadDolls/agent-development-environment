import assert from 'node:assert/strict';
import { test } from 'node:test';
import { fromField, snoozeTimes, toField } from './snooze.ts';

const shown = (now: Date) => snoozeTimes(now).map(({ key, at }) => `${key.slice(12)} ${toField(at)}`);

test('スヌーズの候補は、過ぎたものと、同じ時刻になるものを出さない', () => {
  // 2026-12-25 は金曜日
  assert.deepEqual(shown(new Date(2026, 11, 25, 10, 30)), ['hour 2026-12-25T11:30', 'hours 2026-12-25T13:30', 'evening 2026-12-25T18:00', 'tomorrow 2026-12-26T09:00', 'monday 2026-12-28T09:00']);
  assert.deepEqual(shown(new Date(2026, 11, 25, 18, 0)).slice(2), ['tomorrow 2026-12-26T09:00', 'monday 2026-12-28T09:00']);
  // 日曜日の「明日」は月曜日
  assert.deepEqual(shown(new Date(2026, 11, 27, 20, 0)).slice(2), ['tomorrow 2026-12-28T09:00']);
  // 月曜日には、次の週の月曜日
  assert.deepEqual(shown(new Date(2026, 11, 28, 8, 0)).at(-1), 'monday 2027-01-04T09:00');
});

test('日時の欄の値は、この Mac の時刻で読む', () => {
  const at = fromField('2026-12-26T09:00')!;
  assert.equal(at * 1000, new Date(2026, 11, 26, 9).getTime());
  assert.equal(toField(at), '2026-12-26T09:00');
  assert.equal(fromField(''), null);
});
