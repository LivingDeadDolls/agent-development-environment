import assert from 'node:assert/strict';
import { test } from 'node:test';
import { compare, keyTypes, readFtl, usedKeys } from './messages.mjs';
import { markupProse, scriptProse } from './text.mjs';

const table = (path, source) => ({ path, ...readFtl(path, source) });
/** 違反の文から、場所だけを取り出す */
const places = (problems) => problems.map((p) => p.match(/^\S+?:(?:\d+:)?/)[0]);

test('壊れた文・重なったキー・属性を見つける', () => {
  assert.deepEqual(places(readFtl('a.ftl', 'a = 1\nb.c = 2\na = 3\nd = 4\n    .title = x\n').problems), ['a.ftl:2:', 'a.ftl:3:', 'a.ftl:4:']);
});

test('言語ごとの違い・無い参照・使い方との食い違いを見つける', () => {
  const ja = table('ja.ftl', 'a = { $n }\nb = { -app }{ -none }\nc = x\n');
  const en = table('en.ftl', 'a = { $m }\nb = y\nd = z\n');
  const used = usedKeys([{ path: 'x.ts', text: "t('a', { n: 1 }) t('missing')" }, { path: 'y.rs', text: 'Message::new("b")' }]);
  const problems = compare([ja, en], new Set(['-app']), used).join('\n');
  for (const expected of ['ja.ftl: b が参照している -none', 'en.ftl: a の差し込む値', 'en.ftl: c が無い', 'en.ftl: d は ja.ftl に無い', 'x.ts: missing が ja.ftl に無い', 'ja.ftl: c はどこでも使っていない']) {
    assert.ok(problems.includes(expected), `${expected}\n---\n${problems}`);
  }
  assert.equal(problems.split('\n').length, 6);
});

test('差し込む値を型にする', () => {
  const types = keyTypes(readFtl('a.ftl', 'a = x\nb = { $n ->\n   *[other] { $n } { $m }\n }\n').messages);
  assert.match(types, /'a': Record<never, never>;/);
  assert.match(types, /'b': \{ 'm': string \| number; 'n': string \| number \};/);
});

test('画面に直に書かれた文章を、英語も属性も見つける', () => {
  const source = '<p class="Card">\n  Hello {name}</p>\n{#if a}\n  <i title="Tip" data-x="ok">1</i>\n{/if}\n<style>p { color: red }</style>';
  assert.deepEqual(places(markupProse('a.svelte', source)), ['a.svelte:1:', 'a.svelte:4:']);
  assert.deepEqual(markupProse('a.html', '<!doctype html>\n<html><body><p>{x}</p></body></html>'), []);
});

test('script と式に書かれた日本語を見つける', () => {
  const svelte = "<script lang=\"ts\">\n  const a: string = 'あ'; // コメント\n</script>\n<p>{b ? '件' : t('x')}</p>";
  assert.deepEqual(places(scriptProse('a.svelte', svelte)), ['a.svelte:2:', 'a.svelte:4:']);
  assert.deepEqual(places(scriptProse('a.ts', '/** 説明 */\nconst a = `${n} 件`;\nconst b = "ok";')), ['a.ts:2:']);
});
