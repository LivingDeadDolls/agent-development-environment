import assert from 'node:assert/strict';
import { test } from 'node:test';
import { meterColumns } from './plugin-page.ts';

test('棒の列は、足りない枠のある行が先にあっても、枠の順に並ぶ', () => {
  const row = (...titles: string[]) => ({ meters: titles.map((title) => ({ title, ratio: 0, text: '', tone: null })) });
  assert.deepEqual(meterColumns([row('7d', 'Fable'), row(), row('5h', '7d', 'Fable')]), ['5h', '7d', 'Fable']);
  assert.deepEqual(meterColumns([row('7d', 'Fable'), row('5h', '7d')]), ['5h', '7d', 'Fable']);
  assert.deepEqual(meterColumns([row()]), []);
});
