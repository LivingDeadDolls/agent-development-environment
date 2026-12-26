import assert from 'node:assert/strict';
import { test } from 'node:test';
import { compareCommands, compareShapes, invocations, rustCommands } from './commands.mjs';
import { importsOf, toComponents } from './imports.mjs';
import { compare, readFtl, rustPhrases, tsCalls } from './messages.mjs';
import { stringsOf } from './strings.mjs';
import { styleProblems } from './style.mjs';
import { agentNames, frozenText, japanese, visibleText } from './text.mjs';

/** 違反の文から、場所だけを取り出す */
const places = (problems) => problems.map((p) => p.match(/^\S+?:(?:\d+:)?/)[0]);
const texts = (path, source) => stringsOf(path, source).map((s) => `${s.line}:${s.text}`);

test('画面の呼び出しと Rust のコマンドの食い違いを見つける', () => {
  const rust = rustCommands(`
    #[command]
    pub fn write(app: State<App>, task_id: TaskId, data: Vec<u8>) -> Result<(), Message> {}
    #[command(async)]
    pub async fn board(
        handle: AppHandle,
    ) -> Result<Board, Message> {}
    pub fn helper(x: u8) {}
  `);
  assert.deepEqual([...rust], [['write', ['taskId', 'data']], ['board', []]]);
  const calls = invocations('a.ts', "invoke('board');\ninvoke<void>('write', { taskId, data: [1] });\ninvoke('write', { task, data });\ninvoke('helper', { x });");
  assert.deepEqual(places(compareCommands(rust, calls)), ['a.ts:3:', 'a.ts:4:']);
});

test('本文を丸ごと渡すコマンドと、引数の無いコマンドを区別する', () => {
  const rust = rustCommands("#[command] pub fn write(core: State<Core>, request: Request<'_>) {}\n#[command] pub fn stop() {}");
  const calls = invocations('a.ts', "invoke('write', bytes, { headers });\ninvoke('write');\ninvoke('write', { bytes });\ninvoke('stop', bytes);");
  assert.deepEqual(places(compareCommands(rust, calls)), ['a.ts:2:', 'a.ts:3:', 'a.ts:4:']);
});

test('画面と Rust のデータの形の食い違いを見つける', () => {
  const a = 'pub struct A {\n    /// 説明\n    pub id: Id,\n    pub done_at: String,\n}\n';
  const camel = '#[derive(Serialize)]\n#[serde(rename_all = "camelCase")]\n#[derive(Debug)]\n';
  const compare = (rust, names) => {
    const sources = { 'a.rs': rust, 'a.ts': `export interface A {\n  /** 説明 */\n${names.map((n) => `  ${n}: string;\n`).join('')}}\n` };
    return places(compareShapes([['a.rs', 'A', 'a.ts', 'A']], (path) => sources[path]));
  };
  // Rust の名前のまま届くので、画面で camelCase にすると undefined になる
  assert.deepEqual([compare(a, ['id', 'done_at?']), compare(a, ['id', 'doneAt'])], [[], ['a.ts:']]);
  assert.deepEqual([compare(camel + a, ['id', 'doneAt']), compare(camel + a, ['id', 'done_at'])], [[], ['a.ts:']]);
  assert.deepEqual([compare(a, ['id']), compare('', ['id'])], [['a.ts:'], ['a.ts:']]);
});

test('直に書かれた見た目の値と、部品を使わない要素を見つける', () => {
  const ok = 'border-radius: 50%; border-radius: 0; color: inherit; font-size: var(--text-m); border: 1px solid var(--line); background: color-mix(in srgb, var(--fg) 5%, transparent); background: none';
  const bad = ['color: #fff', 'color: white', 'border: 1px solid rgb(0 0 0)', 'font-size: 12px', 'font: 12px system-ui', 'border-radius: 6px', 'box-shadow: 0 0 2px #000'];
  const style = (rules) => `<p>x</p>\n<style>\n  p {\n    ${rules.join(';\n    ')};\n  }\n</style>`;
  assert.deepEqual(styleProblems('ui/src/features/a/A.svelte', style(ok.split('; '))), []);
  assert.deepEqual(places(styleProblems('a.svelte', style(bad))), bad.map((_, i) => `a.svelte:${i + 4}:`));
  assert.equal(styleProblems('ui/src/features/a/A.svelte', '<dialog><input /><select></select><svg></svg></dialog>').length, 4);
  assert.deepEqual(styleProblems('ui/src/components/A.svelte', '<dialog><input /><svg></svg></dialog>'), []);
  assert.deepEqual(places(styleProblems('a.svelte', '<Dialog title={x} />\n<p title={x}>1</p>')), ['a.svelte:2:']);
});

test('壊れた表を見つける', () => {
  const lines = ['a-a = 1', 'b.c = 2', 'a-a = 3', '-a-a = 4', 'd-d = 5', '    .title = x', 'e-e = { a-a }', 'f-f = { NUMBER($n) }', '-g = { -a-a }', '-h = { $n }', 'word = i', 'j-j = { $fooBar }'];
  const expected = ['2', '3', '4', '5', '7', '8', '9', '10', '11', '12'].map((n) => `a.ftl:${n}:`);
  assert.deepEqual(places(readFtl('a.ftl', `${lines.join('\n')}\n`).problems), expected);
});

test('言語ごとの違い・無い参照・使っていないキーを見つける', () => {
  const brand = readFtl('brand.ftl', '-app-name = X\n');
  const ja = readFtl('ja.ftl', 'a-a = { $n }\nb-b = { -app-name }{ -none }\nc-c = x\n-word = y\n');
  const en = readFtl('en.ftl', '# 説明は日本語でよい\na-a = { $m }\nb-b = （{ -word }）\n-word = z\nd-d = z\napp-name = w\n');
  const problems = compare([ja, en], brand, { strings: [{ text: 'a-a' }], phrases: ['b_b'] });
  const expected = [
    'ja.ftl: b-b が参照している -none が無い',
    'ja.ftl: -word はどこでも使っていない',
    'en.ftl: app-name は brand.ftl の term と同じ名前',
    'en.ftl: b-b が日本語のまま',
    'en.ftl: a-a の差し込む値',
    'en.ftl: c-c が無い',
    'en.ftl: d-d は ja.ftl に無い',
    'en.ftl: app-name は ja.ftl に無い',
    'ja.ftl: c-c はどこでも使っていない',
  ];
  assert.equal(problems.length, expected.length, problems.join('\n'));
  problems.forEach((p, i) => assert.ok(p.startsWith(expected[i]), p));
});

test('文ごとに、画面の型と Rust の関数を作る', () => {
  const { messages } = readFtl('a.ftl', 'a-a = x\nb-b = { $n ->\n   *[other] { $n } { $m }\n }\n');
  assert.match(tsCalls(messages), /\| \[key: 'a-a'\]\n  \| \[key: 'b-b', args: \{ m: string \| number; n: string \| number \}\];/);
  const rust = rustPhrases(messages);
  assert.match(rust, /use kernel::\{Arg, Message\};/);
  assert.match(rust, /pub fn a_a\(\) -> Message \{\n    Message \{ key: "a-a"\.into\(\), args: \[\]\.into\(\) \}/);
  assert.match(rust, /pub fn b_b\(arg_m: Arg, arg_n: Arg\) -> Message \{\n.*args: \[\("m"\.into\(\), arg_m\), \("n"\.into\(\), arg_n\)\]/);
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

test('日本語を見つける', () => {
  const strings = [
    { path: 'a.ts', line: 1, text: 'ok' },
    { path: 'a.ts', line: 2, text: '件' },
  ];
  assert.deepEqual(places(japanese(strings)), ['a.ts:2:']);
});

test('標準のコードにある、エージェントの名前を見つける', () => {
  const at = (path, text) => ({ path, line: 1, text });
  const strings = [at('a.rs', 'claude'), at('b.ts', '/bin/Codex --x'), at('c.rs', 'claudette'), at('plugins/claude/choices.js', 'claude')];
  assert.deepEqual(places(agentNames(strings, ['claude', 'codex'])), ['a.rs:1:', 'b.ts:1:']);
  assert.deepEqual(agentNames(strings, []), []);
  const more = [at('a.rs', 'xay'), at('b.ts', '/bin/x.y'), at('c.rs', 'C++ --help'), at('d.rs', 'c++other')];
  assert.deepEqual(places(agentNames(more, ['x.y', 'c++'])), ['b.ts:1:', 'c.rs:1:']);
});

test('画面に直に書かれた文章を、英語も属性も見つける', () => {
  const source = '<p class="Card">\n  Hello {name}</p>\n{#if a}\n  <i title="Tip" data-x="ok">1</i>\n{/if}\n<style>p { color: red }</style>';
  assert.deepEqual(places(visibleText('a.svelte', source)), ['a.svelte:1:', 'a.svelte:4:']);
  const shown = "<script lang=\"ts\"></script><p title={a ? 'Tip' : t('b-b')}>{a === 'cmp' ? t('c-c') : `x${n}`}{f('arg') || 'Or' + n}</p>\n<i class={a ? 'on' : 'off'}>{@html 'Raw'}</i>";
  const found = visibleText('a.svelte', shown).map((p) => p.match(/「(.*?)」/)[1]);
  assert.deepEqual(found.sort(), ['Or', 'Raw', 'Tip', 'x']);
  assert.deepEqual(visibleText('a.html', '<!doctype html>\n<html><head><style>p { color: red }</style></head><body><script>f()</script></body></html>'), []);
});

test('言語を変えても替わらない文を見つける', () => {
  const lines = ["const a = t('a-a');", "const b = $derived(t('b-b'));", "const c = $derived([{ label: t('c-c') }]);", "const d = () => t('d-d');", 'function e() { return format(key); }', "let f = $state({ label: t('f-f') });", "let { h = t('h-h') } = $props();"];
  assert.deepEqual(places(frozenText('a.svelte', `<script lang="ts">\n${lines.join('\n')}\n</script>\n<p>{t('g-g')}</p>`)), ['a.svelte:2:', 'a.svelte:7:']);
});

test('.svelte の import を、型だけのものも取り出す', () => {
  const source = "<script module>export { x } from './m.ts';</script>\n<script lang=\"ts\">\nimport type { A } from './a.ts';\nlet b: import('./b.ts').B;\n</script>\n{#await import('./c.ts')}{/await}";
  assert.deepEqual(importsOf(source).trim().split('\n').sort(), ['import "./a.ts";', 'import "./b.ts";', 'import "./c.ts";', 'import "./m.ts";']);
});

test('コンポーネントと、同じ名前の .svelte.ts を区別する', () => {
  const components = new Set(['src/a/Home.svelte']);
  const source = "import './Home.svelte';\nimport './Home.svelte.ts';\nimport './state.svelte';\nimport '../a/Home.svelte';";
  const expected = "import './Home.svelte-component';\nimport './Home.svelte.ts';\nimport './state.svelte';\nimport '../a/Home.svelte-component';";
  assert.equal(toComponents('src/a/x.ts', source, components), expected);
});
