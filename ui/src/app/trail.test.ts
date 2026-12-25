import assert from 'node:assert/strict';
import { test } from 'node:test';
import { ago } from './ago.ts';
import { Trail } from './trail.ts';

test('移る前にいた所へ、戻って、また進める', () => {
  const trail = new Trail();
  const at = (path: string) => ({ path, line: 1, column: 0 });
  assert.equal(trail.step(-1, at('a')), undefined);
  trail.leave(at('a'));
  trail.leave(at('b'));
  // 今は c にいる
  assert.equal(trail.step(-1, at('c'))?.path, 'b');
  assert.equal(trail.step(-1, at('b'))?.path, 'a');
  assert.equal(trail.step(-1, at('a')), undefined);
  assert.equal(trail.step(1, at('a'))?.path, 'b');
  assert.equal(trail.step(1, at('b'))?.path, 'c');
  assert.equal(trail.step(-1, at('c'))?.path, 'b');
  // 戻った所から、別の所へ移ると、その先は忘れる
  trail.leave(at('b'));
  assert.equal(trail.step(1, at('d')), undefined);
  assert.equal(trail.step(-1, at('d'))?.path, 'b');
});

test('いつかを、短く書く', () => {
  const now = 1_800_000_000;
  const said = [0, 59, 60, 7200, 86_400, 86_400 * 40, 86_400 * 800].map((past) => ago(now - past, now));
  assert.equal(new Set(said).size, 6, `${said}`);
  assert.equal(ago(now + 100, now), said[0], '時計がずれていて、先の時刻になっていても');
});
