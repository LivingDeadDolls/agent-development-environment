import assert from 'node:assert/strict';
import { test } from 'node:test';
import { findTyped } from './find-typed.ts';

test('打った文字で始まる行へ移る', () => {
  const labels = ['api', 'Web App', 'web-site', 'web tool'];
  assert.equal(findTyped(labels, 'w', 0), 1);
  assert.equal(findTyped(labels, 'w', 1), 2, '同じ文字は次へ進む');
  assert.equal(findTyped(labels, 'ww', 3), 1, '最後まで来たら先頭から');
  assert.equal(findTyped(labels, 'web-', 1), 2);
  assert.equal(findTyped(labels, 'web', 2), 2, '続けて打つ間は、合っている行に留まる');
  assert.equal(findTyped(labels, 'x', 2), -1);
  assert.equal(findTyped(labels, 'a', -1), 0);
});
