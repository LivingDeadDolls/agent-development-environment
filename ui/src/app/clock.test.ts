import assert from 'node:assert/strict';
import { test } from 'node:test';
import { elapsed } from './clock.ts';

test('経った時間は、分・時間・日のうち、いちばん大きいもので書く。1 分までは書かない', () => {
  const digits = (seconds: number) => elapsed(1000, 1000 + seconds)?.match(/^(\d+)(.*)$/)?.slice(1);
  assert.deepEqual([elapsed(1000, 1059), elapsed(1000, 900)], [null, null], '時計がずれて、先の時刻になっていても落ちない');
  const [minute, hour, day] = [60, 3600, 86400].map((unit) => [digits(unit), digits(unit * 2 - 1)]);
  assert.deepEqual([minute, hour, day].map((pair) => pair.map((one) => one?.[0])), [['1', '1'], ['1', '1'], ['1', '1']]);
  assert.equal(new Set([minute, hour, day].map(([one]) => one?.[1])).size, 3, '単位が違う');
  assert.deepEqual([digits(59 * 60)?.[0], digits(23 * 3600)?.[0], digits(30 * 86400)?.[0]], ['59', '23', '30']);
});
