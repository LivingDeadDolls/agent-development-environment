import assert from 'node:assert/strict';
import { test } from 'node:test';
import { sketchPath } from './sketch.ts';

test('書き込んだものの形', () => {
  assert.equal(sketchPath({ tool: 'pen', points: [[1, 2], [3, 4], [5, 6]] }, 1), 'M1 2L3 4L5 6');
  assert.equal(sketchPath({ tool: 'box', points: [[10, 20], [5, 40]] }, 1), 'M10 20H5V40H10Z');
  // 右向き。先は、上下に同じだけ開く
  assert.equal(sketchPath({ tool: 'arrow', points: [[0, 0], [100, 0]] }, 1), 'M0 0L100 0M86.1 -8L100 0L86.1 8');
  assert.equal(sketchPath({ tool: 'arrow', points: [[0, 0], [100, 0]] }, 2), 'M0 0L100 0M72.3 -16L100 0L72.3 16');
  // 動かさずに離しても、壊れた形にならない
  assert.equal(sketchPath({ tool: 'arrow', points: [[7, 7], [7, 7]] }, 1), 'M7 7L7 7M7 7L7 7L7 7');
});
