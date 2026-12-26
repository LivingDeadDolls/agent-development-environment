import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';
import { createFormat } from './translate.ts';

interface Shared {
  /** 言語 → 文言の表 */
  tables: Record<string, string>;
  cases: { why: string; locale: string; message: { key: string; args?: Record<string, string | number> }; text: string }[];
}

const { tables, cases }: Shared = JSON.parse(readFileSync(new URL('../../../crates/message/tests/cases.json', import.meta.url), 'utf8'));

for (const { why, locale, message, text } of cases) {
  test(`Rust と同じ結果: ${why}`, () => assert.equal(createFormat({ locale, source: tables[locale] })(message.key, message.args), text));
}

test('プラグイン設定の行数は英語の単数と複数を読み分ける', () => {
  const source = readFileSync(new URL('../../../messages/en.ftl', import.meta.url), 'utf8');
  const format = createFormat({ locale: 'en', source });
  assert.equal(format('settings-plugin-page-count', { count: 1 }), '1 item');
  assert.equal(format('settings-plugin-page-count', { count: 2 }), '2 items');
});
