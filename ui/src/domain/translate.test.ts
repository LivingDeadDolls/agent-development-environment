import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';
import { createFormat, type MessageLayer } from './translate.ts';

interface Shared {
  layers: MessageLayer[];
  cases: { why: string; message: { key: string; args?: Record<string, string | number> }; text: string }[];
}

const shared: Shared = JSON.parse(readFileSync(new URL('../../../crates/message/tests/cases.json', import.meta.url), 'utf8'));
const format = createFormat(shared.layers);

for (const { why, message, text } of shared.cases) {
  test(`Rust と同じ結果: ${why}`, () => assert.equal(format(message.key, message.args), text));
}
