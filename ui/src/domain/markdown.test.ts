import assert from 'node:assert/strict';
import { test } from 'node:test';
import { disguised, parseFile, parseMarkdown, textsOf, type Block } from './markdown.ts';

const text = (text: string) => ({ type: 'text' as const, text });
const paragraph = (...of: Extract<Block, { type: 'paragraph' }>['of']): Block => ({ type: 'paragraph', of });

test('見出し・強調・コード・リンク・改行を読む', () => {
  assert.deepEqual(parseMarkdown('# 題\n\n1 行目です。\n**2 行目** と `a < b`、[ここ](https://a.example)'), [
    { type: 'heading', depth: 1, of: [text('題')] },
    paragraph(text('1 行目です。'), { type: 'break' }, { type: 'strong', of: [text('2 行目')] }, text(' と '), { type: 'code', text: 'a < b' }, text('、'), {
      type: 'link',
      href: 'https://a.example',
      of: [text('ここ')],
    }),
  ]);
});

test('書かれた HTML は、動かさずに文字のまま見せる', () => {
  assert.deepEqual(parseMarkdown('<img src=x onerror=alert(1)>'), [paragraph(text('<img src=x onerror=alert(1)>'))]);
  assert.deepEqual(parseMarkdown('a <b>c</b> &lt;d&gt; &#x26; &amp;amp; &unknown;'), [paragraph(...['a ', '<b>', 'c', '</b>', ' <d> & &amp; &unknown;'].map(text))]);
  // 文字参照で書いても、見えない文字や、並びを逆にする文字は入らない
  assert.deepEqual(parseMarkdown('a&#x202e;b&#8203;c [d&#x202e;](https://a.example/&#x202e;x)'), [paragraph(text('abc '), { type: 'link', href: 'https://a.example/x', of: [text('d')] })]);
  assert.deepEqual(parseMarkdown('![絵&#x202e;](https://a.example/?q=1)'), [paragraph({ type: 'image', href: 'https://a.example/?q=1', text: '絵', width: null })]);
});

test('アドレスに見える文字のリンクが、別の所へ行くなら、本当の行き先が分かる', () => {
  const cases: [href: string, text: string, place: string | null][] = [
    ['https://evil.example/x', 'https://github.com/a/b', 'evil.example'],
    ['https://evil.example/x', 'github.com/a/b', 'evil.example'],
    ['https://github.com@evil.example/', 'https://github.com', 'evil.example'],
    ['https://github.com.evil.example/', 'www.github.com', 'github.com.evil.example'],
    ['/etc/passwd', 'https://a.example', '/etc/passwd'],
    ['https://www.github.com/a', 'https://github.com/b', null],
    ['http://localhost:5173/', 'http://localhost', null],
    ['https://a.example', '詳しくはこちら', null],
    ['src/login.ts:3', 'src/login.ts', null],
    ['https://a.example', 'README.md', null],
    ['https://evil.example/', '\u200dhttps://git\u200chub.com', 'evil.example'],
    ['https://evil.example/', '公式: https://github.com/login', 'evil.example'],
    ['https://github.com/a', 'https://github.com/a と github.com', null],
    ['bin/deploy.sh', 'deploy.sh', null],
    ['mailto:a@example.com', 'a@example.com', null],
  ];
  for (const [href, text, place] of cases) assert.equal(disguised(href, text), place, `${text} → ${href}`);
});

test('書きかけのコードブロックも、コードとして見せる', () => {
  assert.deepEqual(parseMarkdown('```ts file=a.ts\nconst a = `x`;\n'), [{ type: 'code', lang: 'ts', text: 'const a = `x`;' }]);
});

test('一覧・チェックリスト・引用・表を読む', () => {
  const [list, tasks, quote, table, rule] = parseMarkdown('3. a\n   - b\n\n- [x] 済み\n- [ ] まだ\n\n> 引用\n\n| a | b |\n|:-:|--:|\n| 1 | `2` |\n\n---');
  assert.deepEqual(list, { type: 'list', ordered: true, start: 3, items: [{ checked: null, of: [paragraph(text('a')), { type: 'list', ordered: false, start: 1, items: [{ checked: null, of: [paragraph(text('b'))] }] }] }] });
  assert.deepEqual(tasks, { type: 'list', ordered: false, start: 1, items: [{ checked: true, of: [paragraph(text('済み'))] }, { checked: false, of: [paragraph(text('まだ'))] }] });
  assert.deepEqual(quote, { type: 'quote', of: [paragraph(text('引用'))] });
  assert.deepEqual(table, { type: 'table', align: ['center', 'right'], head: [[text('a')], [text('b')]], rows: [[[text('1')], [{ type: 'code', text: '2' }]]] });
  assert.deepEqual(rule, { type: 'rule' });
});

test('探すための文字は、画面に出るものを、描く順に並べる', () => {
  const source = '# 題\n\n**太**い [字](https://a.example)\n\n- a\n  - `b`\n\n> c\n\n| d | e |\n|---|---|\n| f | ~~g~~ |\n\n```ts\nh\n```\n\n---';
  assert.deepEqual(textsOf(parseMarkdown(source)), ['題', '太い 字', 'a', 'b', 'c', 'd', 'e', 'f', 'g', 'h']);
});

test('自分のファイルは、画像と折りたたみも読み、始まる行が分かる', () => {
  // DOMParser は、画面にしか無い。ここでは、印だけを見分ける
  const html = {
    blocks: (raw: string): Block[] => (raw.startsWith('<details') ? [{ type: 'fold', title: [text('題')], of: [] }] : []),
    inline: (raw: string) => (raw === '<br>' ? [{ type: 'break' as const }] : []),
  };
  const source = '---\ntitle: a\n---\n# 題\n\n![絵](a.png)<br><b>太</b>\n\n<details>\n<summary>題</summary>\n\n中\n\n</details>\n\n後\n';
  assert.deepEqual(parseFile(source, html), [
    { line: 4, block: { type: 'heading', depth: 1, of: [text('題')] } },
    { line: 6, block: paragraph({ type: 'image', href: 'a.png', text: '絵', width: null }, { type: 'break' }, text('太')) },
    { line: 8, block: { type: 'fold', title: [text('題')], of: [paragraph(text('中'))] } },
    { line: 15, block: paragraph(text('後')) },
  ]);
});

test('自分のファイルの数式を読み、値段とは間違えない', () => {
  const html = { blocks: () => [], inline: () => [] };
  const read = (source: string) => parseFile(source, html).map(({ block }) => block);
  assert.deepEqual(read('円は $\\pi r^2$ で、\n\n$$\na = b\n$$\n\n後'), [paragraph(text('円は '), { type: 'math', text: '\\pi r^2' }, text(' で、')), { type: 'math', text: 'a = b' }, paragraph(text('後'))]);
  assert.deepEqual(read('環境変数$HOMEと$PATHを使う'), [paragraph(text('環境変数$HOMEと$PATHを使う'))]);
  assert.deepEqual(read('```math\nx\n```'), [{ type: 'math', text: 'x' }]);
  for (const plain of ['$5 と $10', '$ a $', 'US$5、$x']) assert.deepEqual(read(plain), [paragraph(text(plain))], plain);
  assert.deepEqual(parseMarkdown('$a$'), [paragraph(text('$a$'))], '会話の文は、これまでどおり');
});
