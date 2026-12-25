import assert from 'node:assert/strict';
import { test } from 'node:test';
import { colorsOf, highlight } from './highlight.ts';

Object.assign(globalThis, { document: { adoptedStyleSheets: [] }, CSSStyleSheet: class { replaceSync() {} } });

test('コードは、行ごとに色が分かれ、行をまたぐコメントも分かる', async () => {
  const lines = ['const a = "1";', '/* 長い', 'コメント */', 'b'];
  const found = (await highlight('src/a.ts', lines))!;
  const shown = found.map((colored, i) => colored.map(([from, to]) => lines[i]!.slice(from, to)));
  assert.deepEqual(shown.map((one) => one.includes('const') || one.includes('/* 長い') || one.includes('コメント */')), [true, true, true, false]);
  assert.ok(shown[0]!.includes('"1"'));
  assert.equal(found[1]![0]![2], found[2]![0]![2], '続きの行も、同じ色');
  assert.notEqual(found[0]![0]![2], found[1]![0]![2]);
  assert.equal(await highlight('a.unknown', lines), null);
  assert.equal(await highlight('a.ts', ['a'.repeat(300_000)]), null, '長すぎる');
});

test('差分は、それぞれの側の行の番号で引ける', async () => {
  const hunks = [{ old: 3, new: 3, title: '', lines: [' let a;', '-let b;', '+const c = 1;', ' let d;'] }];
  const { old, new: now } = await colorsOf('a.ts', hunks, null);
  assert.deepEqual([[...old.keys()], [...now.keys()]], [[3, 4, 5], [3, 4, 5]]);
  assert.deepEqual([old.get(4)![0]!.slice(0, 2), now.get(4)![0]!.slice(0, 2)], [[0, 3], [0, 5]]);
  // 後の側の全部があれば、隠れていた行の色も分かる
  const whole = await colorsOf('a.ts', hunks, ['/*', '*/', 'let a;', 'const c = 1;', 'let d;']);
  assert.equal(whole.new.size, 5);
});
