import assert from 'node:assert/strict';
import { test } from 'node:test';
import { pageName, savedPage, shownAddress, withoutHoles } from './page.ts';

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

test('穴の所だけを抜く', () => {
  assert.equal(withoutHoles([]), undefined);
  assert.equal(withoutHoles([{ x: 10, y: 20, width: 30, height: 40 }]), 'path(evenodd, "M0 0h99999v99999h-99999zM10 20h30v40h-30z")');
});
