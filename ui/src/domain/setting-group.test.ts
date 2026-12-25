import assert from 'node:assert/strict';
import { test } from 'node:test';
import { chosenSet } from './setting-group.ts';

const group = {
  keys: ['box', 'ask'],
  sets: [
    { title: 'なし', detail: '', values: { box: '', ask: '' } },
    { title: '全部', detail: '', values: { box: 'full', ask: 'never' } },
  ],
};
const settings = (box: string, ask: string, ownBox: string | null = null, ownAsk: string | null = null) => [
  { key: 'model', value: 'x', own: null },
  { key: 'box', value: box, own: ownBox },
  { key: 'ask', value: ask, own: ownAsk },
];

test('個別の値がセットと同じならその名前、違えばカスタムになる', () => {
  assert.equal(chosenSet(group, settings('', ''), false), 0);
  assert.equal(chosenSet(group, settings('full', 'never'), false), 1);
  assert.equal(chosenSet(group, settings('full', ''), false), 'custom');
});

test('プロジェクトの側では、決めていないものは全体の値で補う', () => {
  assert.equal(chosenSet(group, settings('full', 'never'), true), null);
  assert.equal(chosenSet(group, settings('', 'never', 'full'), true), 1);
  assert.equal(chosenSet(group, settings('full', 'never', '', ''), true), 0);
  assert.equal(chosenSet(group, settings('', '', 'full'), true), 'custom');
});
