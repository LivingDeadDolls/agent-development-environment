import assert from 'node:assert/strict';
import { test } from 'node:test';
import { nextLine, piecesOf } from './writing.ts';

const marked = (text: string) => piecesOf(text).filter((piece) => piece.marked).map((piece) => piece.text);

test('ファイル・コマンド・コードを目立たせ、文字は変えない', () => {
  const text = '/review これを@src/a.ts、@"資料 1.md" と `x` で直して\n```ts\nconst a = `b`;\n```\nme@example.com /no';
  assert.deepEqual(marked(text), ['/review', '@src/a.ts', '@"資料 1.md"', '`x`', '```ts\nconst a = `b`;\n```']);
  assert.equal(piecesOf(text).map((piece) => piece.text).join(''), text);
  // 閉じていないコードは、終わりまで
  assert.deepEqual(marked('a\n```\nb'), ['```\nb']);
  assert.deepEqual([piecesOf('ふつうの文'), piecesOf(`@a ${'x'.repeat(20_000)}`)], [[], []]);
});

test('改行すると、箇条書きや番号が続き、空の行で終わる', () => {
  const next = (marked: string) => {
    const caret = marked.indexOf('|');
    const text = marked.replace('|', '');
    const { insert, erase } = nextLine(text, caret);
    return text.slice(0, caret - erase) + insert + text.slice(caret);
  };
  for (const [before, after] of [
    ['- a|', '- a\n- '],
    ['x\n  * a|b', 'x\n  * a\n  * b'],
    ['9. a|', '9. a\n10. '],
    ['1) a|', '1) a\n2) '],
    ['> a|', '> a\n> '],
    ['- a\n- |', '- a\n'],
    ['  a|', '  a\n  '],
    ['a|', 'a\n'],
    ['-a|', '-a\n'],
    ['2026. 年|', '2026. 年\n2027. '],
  ]) assert.equal(next(before!), after, before);
});
