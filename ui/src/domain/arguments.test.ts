import assert from 'node:assert/strict';
import { test } from 'node:test';
import { joinArguments, splitArguments } from './arguments.ts';

test('空白で分け、引用符の中は分けない', () => {
  for (const [text, all] of [
    ['', []],
    ['  -l   --init-file ~/.x ', ['-l', '--init-file', '~/.x']],
    [`-c "echo a b" 'it"s'`, ['-c', 'echo a b', 'it"s']],
    ['--name="a b"', ['--name=a b']],
    ['""', ['']],
  ] as const) {
    assert.deepEqual(splitArguments(text), all, text);
    assert.deepEqual(splitArguments(joinArguments([...all])), all, text);
  }
});
