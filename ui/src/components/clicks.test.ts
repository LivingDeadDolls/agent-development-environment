import assert from 'node:assert/strict';
import { test } from 'node:test';
import { single } from './clicks.ts';

test('ダブルクリックの 2 回目は捨て、間を空けて続けたものは通す', () => {
  const got: number[] = [];
  const act = single((row: number) => void got.push(row));
  const at = (timeStamp: number) => ({ timeStamp }) as MouseEvent;
  act(at(1000), 1);
  act(at(1100), 2);
  act(at(1400), 3);
  assert.deepEqual(got, [1, 3]);
});
