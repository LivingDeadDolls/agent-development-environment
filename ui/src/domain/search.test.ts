import assert from 'node:assert/strict';
import { test } from 'node:test';
import { guess, readingOf, roman, search, type Sought } from './search.ts';

const readings = new Map(
  Object.entries({
    // macOS が出すもの（crates/adapter-macos/src/reading.rs）
    ログインを直す: 'rogu in wo naosu',
    新しいタスク: 'atarashii tasuku',
    東京の会議: 'toukyou no kaigi',
    ウィンドウの透過: 'u~indou no touka',
    サーバーを足す: 'sābā wo tasu',
    金曜のメモ: "kin'you no memo",
    日本語の資料: 'nippon go no shiryou',
  }).map(([label, words]) => [label, readingOf(words)]),
);
const labels = [...readings.keys(), 'fix login', 'web-app', 'CSV を出す'];
const found = (query: string, items: Sought[] = labels.map((label) => ({ label }))) => search(items, query, readings).map(({ item }) => item.label);

test('ひらがな・カタカナ・全角・半角・ローマ字の、どれで打っても見つかる', () => {
  for (const query of ['ログイン', 'ろぐいん', 'ﾛｸﾞｲﾝ', 'roguin', 'ＲＯＧＵＩＮ', 'なおす', 'naosu', '直す', 'ろぐいん　なお']) assert.deepEqual(found(query), ['ログインを直す'], query);
  for (const query of ['とうきょう', 'toukyou', 'tokyo', 'tōkyō', 'かいぎ']) assert.deepEqual(found(query), ['東京の会議'], query);
  for (const query of ['うぃんどう', 'windou', 'windo']) assert.deepEqual(found(query), ['ウィンドウの透過'], query);
  for (const query of ['さーばー', 'sa-ba-', 'saba']) assert.deepEqual(found(query), ['サーバーを足す'], query);
  for (const query of ['きんよう', 'kinyou', 'kinnyou', "kin'you"]) assert.deepEqual(found(query), ['金曜のメモ'], query);
  for (const query of ['にほんご', 'nihongo', 'にっぽん']) assert.deepEqual(found(query), ['日本語の資料'], query);
  assert.deepEqual([found('ｃｓｖ'), found('WEB')], [['CSV を出す'], ['web-app']]);
});

test('変換の途中でも見つかる', () => {
  for (const query of ['あたr', 'あたらs', 'あたらしい', 'atarasii', 'atarashi']) assert.deepEqual(found(query), ['新しいタスク'], query);
});

test('読みは単語ごとにそろえ、空になった単語を除いて、そろえた後の先頭を覚える', () => {
  assert.deepEqual(readingOf('  ＴＯＵＫＹＯＵ　---  ００７\tﾛｸﾞｲﾝ  12345\n'), { text: 'tokyo007roguin12345', starts: [0, 5, 8, 14] });
  assert.deepEqual(readingOf('か\u3099 ガ ＧＡ nippon にっぽん'), { text: 'gagaganihonnihon', starts: [0, 2, 4, 6, 11] });
  assert.deepEqual(readingOf('dēta de\u0304ta データ ｳｨﾝﾄﾞｳ u~indou'), { text: 'detadetadetawindowindo', starts: [0, 4, 8, 12, 17] });
  assert.deepEqual(readingOf('s h i a a'), { text: 'shiaa', starts: [0, 1, 2, 3, 4] });
  assert.deepEqual(readingOf('･･･\t―\n'), { text: '', starts: [] });
});

test('ローマ字の書き方の違いを、1 つにそろえる', () => {
  for (const same of [
    ['しゃしん', 'shashin', 'syasin', 'syashin'],
    ['マッチャ', 'matcha', 'maccha', 'mattya'],
    ['じゅーす', 'jūsu', 'juusu', 'zyu-su', 'jyusu'],
    ['ちぢむ', 'chidjimu', 'tidimu', 'chijimu'],
    ['つづく', 'tsudzuku', 'tuduku', 'tsuzuku'],
    ['ファイル', 'fairu'],
    ['ヴァイオリン', 'vu~aiorin', 'vaiorin'],
    ['ディスク', 'disuku'],
    ['あんない', 'annai', 'annnai'],
  ]) {
    assert.equal(new Set(same.map(roman)).size, 1, `${same.map((text) => `${text}=${roman(text)}`)}`);
  }
});

test('名前の先頭に近いものから並び、同じなら元の順', () => {
  const items = ['メモ', '新しいタブ', '次のタブ', 'タブを閉じる', 'タブ', 'データブック'].map((label) => ({ label }));
  assert.deepEqual(found('タブ', items), ['タブ', 'タブを閉じる', '新しいタブ', '次のタブ', 'データブック']);
});

test('全部の言葉が要る。場所と別の言い方でも見つかり、名前のほうが先', () => {
  const items = [
    { label: 'fix login', detail: 'web-app' },
    { label: 'fix login', detail: 'cli' },
    { label: 'フォント', detail: 'ターミナル', words: 'terminal font' },
    { label: 'web の設定' },
  ];
  const places = (query: string) => search(items, query).map(({ item }) => items.indexOf(item));
  assert.deepEqual([places('login web'), places('web'), places('font'), places('fix cli font')], [[0], [3, 0], [2], []]);
  assert.deepEqual([places('"fix login"'), places('"login fix"'), places('login fix')], [[0, 1], [], [0, 1]]);
  for (const query of ['"fix login" web', 'web "fix login"', '"fix login" "web-app"', 'web "fix log', '"" web "fix login"']) assert.deepEqual(places(query), [0], query);
  assert.equal(places('').length, 0);
});

test('1 文字の違い・抜け・余り・入れ替わりは、打ち間違いとみなす', () => {
  const near = (query: string) => guess(labels.map((label) => ({ label })), query).map(({ label }) => label);
  for (const query of ['logun', 'lgin', 'logiin', 'logni', 'fxi login']) assert.deepEqual(near(query), query === 'fxi login' ? [] : ['fix login'], query);
  assert.deepEqual([near('ログオン'), near('settnigs')], [['ログインを直す'], []]);
  // 短い言葉は、何にでも似てしまう
  assert.deepEqual([near('lgi'), near('ロゴ'), near('')], [[], [], []]);
  assert.deepEqual(guess([{ label: 'テーマ', words: 'appearance theme' }], 'tehme').length, 1);
});
