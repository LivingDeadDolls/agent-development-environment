import assert from 'node:assert/strict';
import { test } from 'node:test';
import { foundIn, patternOf } from './chat-find.ts';
import type { Item } from './chat.ts';

const places = (items: Item[], text: string) => foundIn(items.map((item, i) => ({ number: i + 1, item })), patternOf(text)!).map(({ number, place }) => `${number}.${place}`);

test('画面に出る文字から探し、印や、リンクの行き先には合わない', () => {
  const items: Item[] = [
    { type: 'user', text: 'Login を直して', attachments: [] },
    { type: 'agent', text: '**lo**gin と `login()`、[ここ](https://login.example)\n\n| login |\n|---|\n| x |' },
    { type: 'tool', title: '`npm test login`', kind: 'execute', progress: 'completed', places: [] },
    { type: 'plan', steps: [{ text: 'login', progress: 'pending' }] },
    { type: 'image', mime: 'image/png' },
    { type: 'subagent', title: '調べる人', detail: 'login を読む', model: '', progress: 'completed', stoppable: false, since: 0 },
  ];
  assert.deepEqual(places(items, 'login'), ['1.0', '2.0', '2.1', '2.2', '3.0', '4.0', '6.0']);
  assert.deepEqual(places(items, '`'), []);
  assert.deepEqual(places(items, 'login()'), ['2.0']);
  assert.equal(patternOf('  '), null);
});
