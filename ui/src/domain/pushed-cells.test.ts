import assert from 'node:assert/strict';
import { test } from 'node:test';
import { pushedCells } from './pushed-cells.ts';

const pushed = (text: string, by: number) => text.slice(0, pushedCells([...text].map((c) => c === ' '), by));

test('続いている文字は一緒に動かし、離れたものは、ぶつかるまで動かさない', () => {
  assert.equal(pushed('foo bar      ', 4), 'foo bar');
  assert.equal(pushed('foo bar      12:34', 4), 'foo bar');
  assert.equal(pushed('foo bar      12:34', 6), 'foo bar      12:34');
  assert.equal(pushed('        │', 4), '');
  assert.equal(pushed('  foo', 4), '  foo');
  assert.equal(pushed('', 4), '');
});
