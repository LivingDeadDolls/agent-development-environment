import assert from 'node:assert/strict';
import { test } from 'node:test';
import { isAtEdge, mentionOf, triggerAt } from './draft.ts';

/** `|` をカーソルとして、候補を出す所を「種類 打った文字 置き換える文字」で返す */
function look(marked: string): string | null {
  const caret = marked.indexOf('|');
  const text = marked.replace('|', '');
  const found = triggerAt(text, caret);
  return found && `${found.kind} ${found.query}<${text.slice(found.from, found.to)}>`;
}

test('@ と / を打った所で、候補を出す', () => {
  for (const [marked, expected] of [
    ['/|', 'command </>'],
    ['/rev|', 'command rev</rev>'],
    ['／rev|', 'command rev<／rev>'],
    ['@|', 'file <@>'],
    ['直して @src/lo|', 'file src/lo<@src/lo>'],
    // 日本語は、空白を入れずに続ける
    ['これを＠ログイン|', 'file ログイン<＠ログイン>'],
    ['（@a|', 'file a<@a>'],
    // 途中を直したら、終わりまでを置き換える
    ['@src/l|ogin.ts を', 'file src/l<@src/login.ts>'],
    ['@"資料 1|', 'file 資料 1<@"資料 1>'],
    [`${'長'.repeat(5000)} @a|`, 'file a<@a>'],
  ] as const)
    assert.equal(look(marked), expected, marked.slice(-20));
});

test('記号でない所では、出さない', () => {
  for (const marked of ['', '|', 'a|', '直して /rev|', '\n/rev|', '/review main|', 'me@example|', 'npm i a@1|', '@a b|', '@"a b" |', '@a|"'.replace('|"', '" |'), `@${'a'.repeat(400)}|`]) assert.equal(look(marked), null, marked.slice(0, 20));
});

test('空白のある名前は、囲んで指す', () => {
  assert.equal(mentionOf('src/login.ts'), '@src/login.ts');
  assert.equal(mentionOf('日本語 フォルダ/a.md'), '@"日本語 フォルダ/a.md"');
  assert.equal(mentionOf('a(1).txt'), '@"a(1).txt"');
});

test('前の指示へ移るのは、初めの行にいるときだけ', () => {
  assert.deepEqual([isAtEdge('a\nb', 1, true), isAtEdge('a\nb', 2, true)], [true, false]);
  assert.deepEqual([isAtEdge('a\nb', 1, false), isAtEdge('a\nb', 2, false)], [false, true]);
  assert.ok(isAtEdge('', 0, true));
});
