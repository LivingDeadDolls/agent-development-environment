import assert from 'node:assert/strict';
import { after, test } from 'node:test';
import { fileURLToPath } from 'node:url';
import { createServer } from 'vite';
import type { Change, Numbered } from '../domain/chat.ts';
import type { ChatPort } from '../ports/chat.ts';

// ほかの試験と同時に動くので、キャッシュを分ける
const vite = await createServer({ root: fileURLToPath(new URL('../..', import.meta.url)), cacheDir: 'node_modules/.vite-chat-test', server: { middlewareMode: true, ws: false }, appType: 'custom', logLevel: 'error' });
after(() => vite.close());
const { Chat } = (await vite.ssrLoadModule('/src/app/chat.svelte.ts')) as typeof import('./chat.svelte.ts');
const { ChatFind } = (await vite.ssrLoadModule('/src/app/chat-find.svelte.ts')) as typeof import('./chat-find.svelte.ts');

const wait = (ms: number) => new Promise((resolve) => setTimeout(resolve, ms));

/** count 個のやり取りのある会話。最後の 100 個だけを読んである。返事には、少しかかる */
async function open(count: number) {
  const all: Numbered[] = Array.from({ length: count }, (_, i) => ({ number: i + 1, item: { type: 'agent', text: `${i + 1} 番目` } }));
  let hear = (_: Change) => {};
  const asked = { items: 0, find: 0 };
  const port = {
    listen: async (_, _within, act) => ((hear = act), () => {}),
    async items(_, _within, before) {
      asked.items++;
      await wait(2);
      return all.slice(Math.max(0, before - 101), before - 1);
    },
    async find(_, text) {
      asked.find++;
      await wait(5);
      return all.filter(({ item }) => 'text' in item && item.text.includes(text));
    },
  } as Partial<ChatPort> as ChatPort;
  const chat = new Chat(1, port);
  chat.open();
  await wait(1);
  const start = (items: Numbered[]) => hear({ start: { view: {} as never, items, draft: null, commands: [] } });
  start(all.slice(-100));
  const say = (text: string) => {
    all.push({ number: all.length + 1, item: { type: 'agent', text } });
    hear({ item: all.at(-1)! });
  };
  return { chat, asked, say, start };
}
const numbers = (chat: InstanceType<typeof Chat>) => chat.entries.map(({ number }) => number);

test('遠い所を続けて頼んでも、同じやり取りを 2 回足さない', async () => {
  const { chat } = await open(1000);
  await Promise.all([chat.reach(600), chat.older(), chat.reach(150), chat.reach(120), chat.reach(300)]);
  assert.deepEqual(numbers(chat), Array.from({ length: 1000 - 100 }, (_, i) => i + 101));
  assert.equal(chat.more, true);
  await chat.reach(1);
  assert.deepEqual([numbers(chat)[0], numbers(chat).length, chat.more], [1, 1000, false]);
});

test('読んでいる間に会話が戻されたら、前のやり取りを混ぜない', async () => {
  const { chat, start } = await open(1000);
  const reading = chat.reach(500);
  start([{ number: 5, item: { type: 'agent', text: '戻した先' } }, { number: 1001, item: { type: 'rewound', turns: 9 } }]);
  await reading;
  assert.deepEqual([numbers(chat), chat.more], [[5, 1001], true]);
  await chat.older();
  assert.deepEqual([numbers(chat), chat.more], [[1, 2, 3, 4, 5, 1001], false]);
});

test('会話の中を、新しいほうから順に移り、増えても今いる所から続ける', async () => {
  const { chat, asked, say } = await open(1000);
  const find = new ChatFind(chat);
  const now = () => [find.now?.number, find.at, find.found.length];
  // 打っている途中のものは探さない
  await Promise.all([find.find('9', 'older'), find.find('99 番', 'older')]);
  assert.deepEqual([now(), asked.find], [[999, 9, 10], 1]);
  await find.find('99 番', 'older');
  assert.deepEqual(now(), [899, 8, 10]);
  say('また 99 番');
  await find.find('99 番', 'newer');
  assert.deepEqual([now(), asked.find], [[999, 9, 11], 2]);
  await find.find('99 番', 'newer');
  await find.find('99 番', 'newer');
  assert.deepEqual(now(), [99, 0, 11], '終わりの次は、初めに戻る');
  await find.find('', 'older');
  assert.deepEqual(now(), [undefined, 0, 0]);
});
