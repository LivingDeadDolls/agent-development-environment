import assert from 'node:assert/strict';
import { test } from 'node:test';
import { byDay, frequent, lookOf, nextZoom, notesIn, pageName, savedPage, shownAddress, suggested, withoutHoles } from './page.ts';

test('アドレスは読める形にし、行き先を偽れる文字はそのまま見せない', () => {
  for (const [url, shown] of [
    ['https://a.example/', 'https://a.example'],
    ['http://localhost:3000/', 'http://localhost:3000'],
    ['https://a.example/%E6%97%A5%E6%9C%AC?q=%E8%AA%9E', 'https://a.example/日本?q=語'],
    // 区切りの文字と空白は、読める形にすると、別の URL に見える
    ['https://a.example/a%2Fb%20c', 'https://a.example/a%2Fb%20c'],
    ['https://a.example/%E2%80%AEfdp.exe', 'https://a.example/%E2%80%AEfdp.exe'],
    ['https://a.example/%FF', 'https://a.example/%FF'],
    // 打ち直さずに Enter を押しても、同じ所が開くように
    ['https://a.example/100%25?a=%2525', 'https://a.example/100%25?a=%2525'],
    ['', ''],
  ]) {
    assert.equal(shownAddress(url!), shown);
  }
});

test('タブの名前は、題か、サイトの名前', () => {
  assert.equal(pageName({ url: 'https://a.example/x', title: ' A ' }), 'A');
  assert.equal(pageName({ url: 'http://localhost:3000/x', title: '' }), 'localhost:3000');
  assert.equal(pageName({ url: 'about:blank', title: '' }), 'about:blank');
  assert.equal(pageName(savedPage('1.2', { url: 1, title: null })), '');
  assert.equal(pageName(savedPage('1.2', null)), '');
});

const visit = (url: string, title = '', count = 1, last = 0) => ({ url, title, count, last });

test('打ったものに合うページを、よく見る順に出す', () => {
  const visits = [visit('https://b.example/', 'メモ', 1), visit('https://a.example/x', 'A の一覧', 3), visit('https://c.example/?u=a.example', '', 9)];
  const found = (typed: string, opened: { url: string; title: string }[] = []) => suggested(typed, visits, opened).map(({ url }) => url);
  assert.deepEqual(found('a.ex'), ['https://a.example/x', 'https://c.example/?u=a.example'], '打ち始めと同じホストが先');
  assert.deepEqual(found('一覧 a.example'), ['https://a.example/x']);
  assert.deepEqual(found('メモ', [{ url: 'https://d.example/', title: 'メモ帳' }]), ['https://d.example/', 'https://b.example/'], '開いているものが先');
  assert.deepEqual([found(' '), found('zzz')], [[], []]);
});

test('よく見るページは、1 つのサイトから 2 つまで', () => {
  const visits = [1, 2, 3].map((n) => visit(`https://a.example/${n}`, '', 10 - n)).concat(visit('https://b.example/', '', 1));
  assert.deepEqual(frequent(visits).map(({ url }) => url), ['https://a.example/1', 'https://a.example/2', 'https://b.example/']);
});

test('履歴は、見た日ごとに分ける', () => {
  const at = (day: number, hour: number) => new Date(2026, 0, day, hour).getTime() / 1000;
  const days = byDay([visit('c', '', 1, at(2, 9)), visit('b', '', 1, at(2, 1)), visit('a', '', 1, at(1, 23))]);
  assert.deepEqual(days.map((all) => all.map(({ url }) => url)), [['c', 'b'], ['a']]);
});

test('見え方は、使えるものだけを読む', () => {
  assert.deepEqual(lookOf({ look: { size: [390, 844], mobile: true, scheme: 'dark' } }), { size: [390, 844], mobile: true, scheme: 'dark' });
  const usual = { size: null, mobile: false, scheme: 'system' };
  for (const data of [null, {}, { look: null }, { look: { size: [1, 844], scheme: 'x' } }, { look: { size: '390x844' } }]) assert.deepEqual(lookOf(data), usual);
});

test('拡大率は、決まった割合に移る', () => {
  assert.deepEqual([nextZoom(100, true), nextZoom(100, false), nextZoom(105, true), nextZoom(500, true), nextZoom(25, false)], [110, 90, 110, 500, 25]);
});

test('メモは、読めるものだけを出す', () => {
  const note = { id: 1, text: 'a', kind: 'ask', selector: '#a', label: 'p#a' };
  assert.deepEqual(notesIn({ notes: [note, null, { id: 2 }, 'x'] }), [note]);
  for (const data of [null, undefined, 'x', { notes: { id: 1 } }]) assert.deepEqual(notesIn(data), []);
});

test('穴の所だけを抜く', () => {
  assert.equal(withoutHoles([]), undefined);
  assert.equal(withoutHoles([{ x: 10, y: 20, width: 30, height: 40 }]), 'path(evenodd, "M0 0h99999v99999h-99999zM10 20h30v40h-30z")');
});
