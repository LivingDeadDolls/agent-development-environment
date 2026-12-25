import assert from 'node:assert/strict';
import { test } from 'node:test';
import { Steps } from './steps.ts';

test('直す前に戻せる。続けて打ったものは、まとめて戻る', () => {
  const steps = new Steps();
  steps.take('', 'a');
  steps.take('a', 'ab', true);
  steps.take('ab', 'x');
  assert.deepEqual([steps.back('x'), steps.back('ab'), steps.back('')], ['ab', '', null]);
});

test('間に、ほかの変更が入ったら、それを消さない', () => {
  const steps = new Steps();
  steps.take('one', 'mine');
  assert.equal(steps.back('agent'), null, '外で書き換えられた');
  steps.take('one', 'mine');
  steps.take('agent', 'agent!', true);
  assert.equal(steps.back('agent!'), 'agent');
  assert.equal(steps.back('agent'), null);
});
