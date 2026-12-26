import assert from 'node:assert/strict';
import { after, test } from 'node:test';
import { fileURLToPath } from 'node:url';
import { createServer } from 'vite';
import { readingOf, search } from '../domain/search.ts';

const vite = await createServer({ root: fileURLToPath(new URL('../..', import.meta.url)), cacheDir: 'node_modules/.vite-readings-test', server: { middlewareMode: true, ws: false }, appType: 'custom', logLevel: 'error' });
after(() => vite.close());
const { Readings } = await vite.ssrLoadModule('/src/app/readings.svelte.ts');

test('同じ単語が何度も出るときも、違う単語ばかりのときも、1 件ずつの読みと同じ', async () => {
  const words = Array.from({ length: 500 }, (_, i) => i % 2 ? 'ｳｨﾝﾄﾞｳ --- de\u0304ta ００７ ｳｨﾝﾄﾞｳ' : `shi${i} Ａ${i} きゃ${i} \tが${i} ${i}`);
  const labels = words.map((_, i) => `項目${i}`);
  const store = new Readings({ readings: async () => words });
  await store.learn(labels);
  assert.deepEqual([...store.all], labels.map((label, i) => [label, readingOf(words[i])]));
});

test('届いた分から探せて、途中で失敗しても先へ進む。次に聞くのは失敗した分だけ', async () => {
  const labels = Array.from({ length: 1001 }, (_, i) => `東京${i}`);
  const asked: string[][] = [];
  const waiting = Promise.withResolvers<void>();
  const second = Promise.withResolvers<string[]>();
  const store = new Readings({
    readings: async (part: string[]) => {
      asked.push(part);
      if (asked.length === 2) {
        waiting.resolve();
        return second.promise;
      }
      return part.map((label) => label === '余白' ? 'yohaku' : `toukyou ${label.slice(2)}`);
    },
  });
  const loading = store.learn(['abc', ...labels, labels[0]]);
  await waiting.promise;
  const first = store.all;
  const found = () => search(labels.map((label) => ({ label })), 'ＴＯＫＹＯ', store.all).map(({ item }) => item.label);
  assert.deepEqual(found(), labels.slice(0, 500));
  await store.learn(['余白']);
  second.reject(new Error());
  await loading;
  assert.deepEqual(found(), [...labels.slice(0, 500), labels[1000]]);
  assert.deepEqual(store.all.get('余白'), readingOf('yohaku'));
  assert.equal(first.size, 500);
  await store.learn(labels);
  assert.deepEqual(asked, [labels.slice(0, 500), labels.slice(500, 1000), ['余白'], labels.slice(1000), labels.slice(500, 1000)]);
  assert.deepEqual(found(), labels);
});
