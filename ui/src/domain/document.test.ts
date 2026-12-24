import assert from 'node:assert/strict';
import { test } from 'node:test';
import { baseName, fileData, folderOf, indentOf, smallestChange } from './document.ts';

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
