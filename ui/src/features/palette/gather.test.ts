import assert from 'node:assert/strict';
import { test } from 'node:test';
import type { Found, Source } from '../../app/sources.ts';
import { gather, parse } from './gather.ts';

const items = (...labels: string[]): Found[] => labels.map((label) => ({ id: label, label, icon: 'folder' }));
const sources: Source[] = [
  { id: 'task', title: () => 'T', first: (all) => all.slice(0, 1) },
  { id: 'act', title: () => 'A', mark: '>', first: (all) => all },
  { id: 'file', title: () => 'F' },
];
const loaded = { task: items('fix login', 'タブを直す'), act: items('新しいタブ', 'タブ', '設定'), file: items('login.ts') };
const shown = (query: string, asked = {}) => gather(sources, loaded, asked, query, new Map()).map(({ title, rows }) => [title, ...rows.map(({ id }) => id)]);

test('打つ前は、元が選んだものだけ。打つと、いちばん合う元から並ぶ', () => {
  assert.deepEqual(shown(' '), [['T', 'task.fix login'], ['A', 'act.新しいタブ', 'act.タブ', 'act.設定']]);
  assert.deepEqual(shown('タブ'), [['A', 'act.タブ', 'act.新しいタブ'], ['T', 'task.タブを直す']]);
  assert.deepEqual(shown('login'), [['F', 'file.login.ts'], ['T', 'task.fix login']]);
});

test('記号で始めると、その元だけ。全角でも同じ', () => {
  for (const query of ['>タブ', '＞ タブ', ' > タブ']) assert.deepEqual(shown(query), [['A', 'act.タブ', 'act.新しいタブ']], query);
  assert.equal(shown('>')[0].length, 4);
  assert.deepEqual([parse(sources, '> a b').word, parse(sources, ' A b ').word], ['a b', 'A b']);
});

test('似た名前は、どこにも無いときだけ出る', () => {
  assert.deepEqual(shown('logni'), [['T', 'task.fix login'], ['F', 'file.login.ts']]);
  assert.deepEqual(shown('login.tx'), [['F', 'file.login.ts']]);
  assert.deepEqual(shown('zzzz'), []);
});

test('後から届いたものは、下に足す', () => {
  assert.deepEqual(shown('login', { task: items('talk') }), [['F', 'file.login.ts'], ['T', 'task.fix login'], ['T', 'task.talk']]);
  assert.deepEqual(shown('', { task: items('talk') }).length, 2);
});

test('1 つの見出しに、たくさんは出さない', () => {
  const many = { file: items(...Array.from({ length: 5000 }, (_, i) => `a${i}`)) };
  assert.equal(gather(sources, many, {}, 'a', new Map())[0].rows.length, 20);
});
