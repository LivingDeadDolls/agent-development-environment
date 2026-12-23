import assert from 'node:assert/strict';
import { test } from 'node:test';
import { trimIndent } from './trim-indent.ts';

test('そろって付いている空白だけを除き、段の違いは残す', () => {
  assert.equal(trimIndent('  a\n    b\n\n  c', 0), 'a\n  b\n\nc');
  assert.equal(trimIndent('a\n    b', 0), 'a\n    b');
  assert.equal(trimIndent('    a', 0), 'a');
  assert.equal(trimIndent('', 0), '');
});

test('1 行目を途中から選んでも、2 行目からの空白を除く', () => {
  assert.equal(trimIndent('a\n    b', 2), 'a\n  b');
  assert.equal(trimIndent('a\n  b', 9), 'a\nb');
  assert.equal(trimIndent(' a\n  b', 1), 'a\nb');
});
