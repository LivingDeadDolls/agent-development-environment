import assert from 'node:assert/strict';
import { test } from 'node:test';
import { importsOf } from './imports.mjs';
import { compare, keyTypes, readFtl } from './messages.mjs';
import { stringsOf } from './strings.mjs';
import { agentNames, japanese, visibleText } from './text.mjs';

/** 違反の文から、場所だけを取り出す */
const places = (problems) => problems.map((p) => p.match(/^\S+?:(?:\d+:)?/)[0]);
const texts = (path, source) => stringsOf(path, source).map((s) => `${s.line}:${s.text}`);

test('壊れた表を見つける', () => {
  const lines = ['a = 1', 'b.c = 2', 'a = 3', '-a = 4', 'd = 5', '    .title = x', 'e = { a }', 'f = { NUMBER($n) }', '-g = { -a }'];
  assert.deepEqual(places(readFtl('a.ftl', `${lines.join('\n')}\n`).problems), ['a.ftl:2:', 'a.ftl:3:', 'a.ftl:4:', 'a.ftl:5:', 'a.ftl:7:', 'a.ftl:8:', 'a.ftl:9:']);
});

test('言語ごとの違い・無い参照・使い方との食い違いを見つける', () => {
  const brand = readFtl('brand.ftl', '-app = X\n');
  const ja = readFtl('ja.ftl', 'a = { $n }\nb = { -app }{ -none }\nc = x\n-word = y\n');
  const en = readFtl('en.ftl', 'a = { $m }\nb = { -word }\n-word = z\nd = z\napp = w\n');
  const strings = [
    { path: 'x.ts', line: 1, text: 'a' },
    { path: 'y.rs', line: 2, text: 'b', messageKey: true },
    { path: 'y.rs', line: 3, text: 'missing', messageKey: true },
  ];
  const problems = compare([ja, en], brand, strings);
  const expected = [
    'ja.ftl: b が参照している -none が無い',
    'ja.ftl: -word はどこでも使っていない',
    'en.ftl: app は brand.ftl の term と同じ名前',
    'en.ftl: a の差し込む値',
    'en.ftl: c が無い',
    'en.ftl: d は ja.ftl に無い',
    'en.ftl: app は ja.ftl に無い',
    'y.rs:3: missing が ja.ftl に無い',
    'ja.ftl: c はどこでも使っていない',
  ];
  assert.equal(problems.length, expected.length, problems.join('\n'));
  problems.forEach((p, i) => assert.ok(p.startsWith(expected[i]), p));
});

test('差し込む値を型にする', () => {
  const types = keyTypes(readFtl('a.ftl', 'a = x\nb = { $n ->\n   *[other] { $n } { $m }\n }\n').messages);
  assert.match(types, /'a': Record<never, never>;/);
  assert.match(types, /'b': \{ 'm': string \| number; 'n': string \| number \};/);
});

test('コードの文字列を、書く場所によらず取り出す', () => {
  assert.deepEqual(texts('a.ts', "// 'x'\nconst a = `h${n}m${n}t`;\nconst b = \"d\";"), ['2:h', '2:m', '2:t', '3:d']);
  const svelte = [
    "<script lang=\"ts\">let a: 'type' = 'value'; // 'comment'</script>",
    "{#if a === 'if'}{@const b = 'const'}{:else}{#each ['each'] as c}<i {c}></i>{/each}{/if}",
    "<p class=\"plain {a === 'attr' ? 'x' : `y`}\" class:on={a === 'directive'} onclick={() => f('handler')}>text</p>",
  ];
  const found = texts('a.svelte', svelte.join('\n')).map((s) => s.trim());
  for (const s of ['1:type', '1:value', '2:if', '2:const', '2:each', '3:plain', '3:attr', '3:x', '3:y', '3:directive', '3:handler']) assert.ok(found.includes(s), `${s} が無い: ${found}`);
  assert.ok(!found.some((s) => /comment|text/.test(s)), String(found));
  assert.deepEqual(texts('a.html', "<!doctype html>\n<html><body><style>p { color: red }</style>\n<script>\nf('js')</script></body></html>"), ['4:js']);
});

test('日本語とエージェントの名前を見つける', () => {
  const strings = [
    { path: 'a.ts', line: 1, text: 'ok' },
    { path: 'a.ts', line: 2, text: '件' },
    { path: 'crates/agent/a.rs', line: 3, text: 'Claude Code' },
    { path: 'crates/adapter-claude/a.rs', line: 4, text: 'claude' },
    { path: 'plugins/x/a.ts', line: 5, text: 'codex' },
  ];
  assert.deepEqual(places(japanese(strings)), ['a.ts:2:']);
  assert.deepEqual(places(agentNames(strings)), ['crates/agent/a.rs:3:']);
});

test('画面に直に書かれた文章を、英語も属性も見つける', () => {
  const source = '<p class="Card">\n  Hello {name}</p>\n{#if a}\n  <i title="Tip" data-x="ok">1</i>\n{/if}\n<style>p { color: red }</style>';
  assert.deepEqual(places(visibleText('a.svelte', source)), ['a.svelte:1:', 'a.svelte:4:']);
  assert.deepEqual(visibleText('a.html', '<!doctype html>\n<html><head><style>p { color: red }</style></head><body><script>f()</script></body></html>'), []);
});

test('.svelte の import を、型だけのものも取り出す', () => {
  const source = "<script module>export { x } from './m.ts';</script>\n<script lang=\"ts\">\nimport type { A } from './a.ts';\nlet b: import('./b.ts').B;\n</script>\n{#await import('./c.ts')}{/await}";
  assert.deepEqual(importsOf(source).trim().split('\n').sort(), ['import "./a.ts";', 'import "./b.ts";', 'import "./c.ts";', 'import "./m.ts";']);
});
