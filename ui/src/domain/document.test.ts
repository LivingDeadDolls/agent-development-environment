import assert from 'node:assert/strict';
import { test } from 'node:test';
import { baseName, fileData, folderOf, indentOf, lineBefore, smallestChange, withPlace } from './document.ts';

test('変わった所だけの変更になる', () => {
  const change = (before: string, after: string) => {
    const found = smallestChange(before, after);
    if (found) assert.equal(before.slice(0, found.from) + found.insert + before.slice(found.to), after);
    return found && [found.from, found.to, found.insert];
  };
  assert.deepEqual(change('a\nb\nc', 'a\nx\nc'), [2, 3, 'x']);
  assert.deepEqual([change('ab', 'ab'), change('', 'a'), change('aaa', 'aa')], [null, [0, 0, 'a'], [2, 3, '']]);
  assert.deepEqual(change('abab', 'ab'), [2, 4, '']);
});

test('字下げは、そのファイルの書き方に合わせる', () => {
  assert.equal(indentOf('a {\n    b {\n        c\n    }\n}\n'), '    ');
  assert.equal(indentOf('a:\n  - b\n  - c:\n    d\n'), '  ');
  assert.equal(indentOf('a {\n\tb\n}\n'), '\t');
  assert.equal(indentOf('a\n b\n'), '  ');
});

test('ペインの data は、形を確かめてから使う', () => {
  assert.deepEqual([fileData({ path: 'a', line: 3 }), fileData({ path: 1 }), fileData(null), fileData('a')], [{ path: 'a', line: 3 }, null, null, null]);
  assert.deepEqual([baseName('a/b.rs'), baseName('b.rs'), folderOf('a/b/c.rs'), folderOf('c.rs')], ['b.rs', 'b.rs', 'a/b', '']);
});

test('場所つきの文字は、中の囲みより長い囲みで包む', () => {
  assert.equal(withPlace('src/a.ts', 3, 3, 'x'), 'src/a.ts:3\n```\nx\n```\n');
  assert.equal(withPlace('a.md', 1, 3, '```\nx\n```'), 'a.md:1-3\n````\n```\nx\n```\n````\n');
});

test('直した後の行が、直す前のどの行かが分かる', () => {
  const before = 'a\nb\nc\nd\n';
  const lines = (after: string) => after.split('\n').slice(0, -1).map((_, i) => lineBefore(before, after, i + 1));
  assert.deepEqual(lines(before), [1, 2, 3, 4]);
  assert.deepEqual(lines('a\nb!\nc\nd\n'), [1, null, 3, 4]);
  // 行を足した・消した
  assert.deepEqual(lines('a\nb\nnew\nc\nd\n'), [1, 2, null, null, 4]);
  assert.deepEqual(lines('a\nd\n'), [1, null]);
});
