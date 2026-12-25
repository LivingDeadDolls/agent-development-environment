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
const shown = (query: string, asked = {}) => gather(sources, loaded, asked, query, new Map(), String).map(({ title, rows }) => [title, ...rows.map(({ id }) => id.replace(/\.\d+/, ''))]);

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

test('後から届いても、もう出ている行は動かない', () => {
  const rows = (asked = {}) =>
    gather(sources, { file: items(...Array.from({ length: 20 }, (_, i) => `login${i}`)) }, asked, 'login', new Map(), String, items('作る', '開く')).flatMap(({ rows }) => rows.map(({ id }) => id));
  const before = rows();
  assert.deepEqual([before.length, before.at(-2), before.at(-1)], [22, 'other.0.作る', 'other.1.開く']);
  const after = rows({ task: items(...Array.from({ length: 9 }, (_, i) => `talk${i}`)) });
  assert.deepEqual([after.slice(0, 22), after.length, after.at(-1)], [before, 29, 'task.6.more']);
});

test('出しきれない分は、続きが出る行にまとめる', async () => {
  const many = { ...loaded, file: items(...Array.from({ length: 5000 }, (_, i) => `login${i}`)) };
  const rows = (query: string) => gather(sources, many, {}, query, new Map(), (count) => `+${count}`).map(({ rows }) => rows);
  const [files, tasks] = rows('login');
  assert.deepEqual([files.length, files.at(-1)!.label, files.at(-1)!.deeper, tasks.length], [7, '+4994', true, 1]);
  assert.equal((await files.at(-1)!.next!()).length, 5000);
  assert.equal(rows('login4')[0].length, 101, 'ほかの見出しが無ければ、多めに出す');
});
