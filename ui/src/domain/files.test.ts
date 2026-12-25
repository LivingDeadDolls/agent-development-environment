import assert from 'node:assert/strict';
import { test } from 'node:test';
import { below, linkedPath, foldersAbove, inOrder, isWithin, rowsOf, sameNames, shownName, type Entry, type Listing } from './files.ts';

const entry = (path: string, more: Partial<Entry> = {}): Entry => ({ path, name: path.split('/').at(-1)!, folder: false, link: false, ignored: false, ...more });
const folder = (path: string, more: Partial<Entry> = {}) => entry(path, { folder: true, ...more });
const list = (...entries: Entry[]): Listing => ({ entries, more: 0 });

test('フォルダが先で、数字は大きさの順に並ぶ', () => {
  const names = ['b10.md', 'b9.md', 'z', 'あ', 'A.md', 'a.md', 'イ'].map((name) => entry(name));
  assert.deepEqual([...names, folder('src'), folder('.git2')].sort(inOrder).map(({ name }) => name), ['.git2', 'src', 'a.md', 'A.md', 'b9.md', 'b10.md', 'z', 'あ', 'イ']);
});

test('開いているフォルダの中だけが、段を下げて並ぶ', () => {
  const lists = { '': list(folder('src/main'), folder('target', { ignored: true }), entry('a.rs')), 'src/main': list(entry('src/main/b.rs')), target: { entries: [entry('target/x')], more: 3 }, closed: list(entry('closed/c')) };
  const rows = (open: string[]) => rowsOf(lists, new Set(open), {}).map(({ path, depth, open: on, ignored, more }) => `${depth} ${path}${on ? ' 開' : ''}${ignored ? ' 無視' : ''}${more ? ` +${more}` : ''}`);
  assert.deepEqual(rows([]), ['0 src/main', '0 target 無視', '0 a.rs']);
  assert.deepEqual(rows(['src/main', 'target', 'gone']), ['0 src/main 開', '1 src/main/b.rs', '0 target 開 無視', '1 target/x 無視', '1 target/ 無視 +3', '0 a.rs']);
  lists['src/main'] = undefined as unknown as Listing;
  assert.deepEqual(rows(['src/main']), ['0 src/main', '0 target 無視', '0 a.rs'], 'まだ読んでいないもの');
  assert.deepEqual(rowsOf({}, new Set(), {}), []);
});

test('まるごと新しいフォルダの中のものにも、新しい印が付く', () => {
  const lists = { '': list(folder('new'), folder('old')), new: list(folder('new/deep')), 'new/deep': list(entry('new/deep/a')), old: list(entry('old/a'), entry('old/b')) };
  const marks = { new: 'added', 'new/': 'added', old: 'changed', 'old/a': 'changed' } as const;
  const rows = rowsOf(lists, new Set(['new', 'new/deep', 'old']), marks);
  assert.deepEqual(rows.map(({ path, mark }) => [path, mark]), [['new', 'added'], ['new/deep', 'added'], ['new/deep/a', 'added'], ['old', 'changed'], ['old/a', 'changed'], ['old/b', null]]);
  // 1 行につながったフォルダの、途中からまるごと新しい。見ているフォルダごと新しい
  const joined = { '': list(folder('.github/workflows', { name: '.github/workflows' })) };
  assert.equal(rowsOf(joined, new Set(), { '.github': 'added', '.github/': 'added' })[0].mark, 'added');
  assert.equal(rowsOf(joined, new Set(), { '/': 'added' })[0].mark, 'added');
});

test('濁点の分かれた名前にも、git の印が付く', () => {
  const apart = 'ガイド.md'.normalize('NFD');
  assert.equal(rowsOf({ '': list(entry(apart)) }, new Set(), sameNames({ 'ガイド.md': 'changed' }))[0].mark, 'changed');
  assert.equal(rowsOf({ '': list(entry('ガイド.md')) }, new Set(), sameNames({ [apart]: 'added' }))[0].mark, 'added');
});

test('名前の中の見えない文字は、印にして出す', () => {
  assert.equal(shownName('a\nb\t\u202egpj.exe 日本語 é'), 'a␊b␉\ufffdgpj.exe 日本語 é');
});

test('フォルダの中かは、名前の区切りで見る', () => {
  assert.deepEqual([isWithin('src/a', 'src'), isWithin('src', 'src'), isWithin('src2/a', 'src'), isWithin('a', '')], [true, true, false, true]);
  assert.deepEqual([foldersAbove('a/b/c'), foldersAbove('a')], [['a', 'a/b'], []]);
});

test('書いてある場所を、作業フォルダから見たパスにする', () => {
  assert.deepEqual([below('docs/a', '../img/x.png'), below('', './x.png'), below('docs', 'images//x.png')], ['docs/img/x.png', 'x.png', 'docs/images/x.png']);
  assert.equal(below('docs', '../../x.png'), null);
  const linked = ['a%20b.png?x=1#y', '/img/a.png', 'https://a.example/x.png', '//a.example/x.png', '#top', 'data:image/png;base64,AA', '%zz', ''];
  assert.deepEqual(linked.map((one) => linkedPath('docs', one)), ['docs/a b.png', 'img/a.png', null, null, null, null, null, null]);
});
