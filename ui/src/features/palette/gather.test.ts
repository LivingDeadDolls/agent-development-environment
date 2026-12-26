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

const page = (found: Found[], query = '') => gather([{ id: 'next', title: () => '', first: (all) => all }], { next: found }, {}, query, new Map(), String)[0].rows;

test('複数の見出しから「ほか」を選ぶと、その見出しの先頭から続きをたどれる', async () => {
  const many = { ...loaded, file: items(...Array.from({ length: 5000 }, (_, i) => `login${i}`)) };
  const rows = (query: string) => gather(sources, many, {}, query, new Map(), (count) => `+${count}`).map(({ rows }) => rows);
  const [files, tasks] = rows('login');
  assert.deepEqual([files.length, files.at(-1)!.label, files.at(-1)!.deeper, tasks.length], [7, '+4994', true, 1]);
  const all = await files.at(-1)!.next!();
  assert.equal(all.length, 5000);
  const first = page(all);
  const second = page(await first.at(-1)!.next!());
  assert.deepEqual([first[0].label, first[6].label, second[0].label], ['login0', 'login6', 'login100']);
  assert.equal(rows('login4')[0].length, 101, 'ほかの見出しが無ければ、多めに出す');
});

test('見出しが 1 つの「ほか」は、続きだけを出し、最後の 1 件までたどれる', async () => {
  const all = items(...Array.from({ length: 201 }, (_, i) => `login${i}`));
  const first = page(all, 'login');
  const second = page(await first.at(-1)!.next!());
  const last = page(await second.at(-1)!.next!());
  assert.deepEqual([first.at(-1)!.label, second.at(-1)!.label, last.length], ['101', '1', 1]);
  assert.deepEqual([...first, ...second, ...last].filter(({ next }) => !next).map(({ label }) => label), all.map(({ label }) => label));
});
