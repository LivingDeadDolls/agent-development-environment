import assert from 'node:assert/strict';
import { after, test } from 'node:test';
import { fileURLToPath } from 'node:url';
import { createServer } from 'vite';

// ほかのテストと同時に動くので、キャッシュを分ける
const vite = await createServer({ root: fileURLToPath(new URL('../..', import.meta.url)), cacheDir: 'node_modules/.vite-draft-test', server: { middlewareMode: true, ws: false }, appType: 'custom', logLevel: 'error' });
after(() => vite.close());
Object.assign(globalThis, { window: globalThis });
const later = (ms = 0) => new Promise((done) => setTimeout(done, ms));

/** core の代わり。文と、付けたもの、送ったものを覚える。attach は、go を呼ぶまで終わらない */
async function desk() {
  const { Draft, written } = await vite.ssrLoadModule('/src/app/draft.svelte.ts');
  const core = { text: '', files: [] as string[], sent: [] as string[], errors: [] as string[], refuse: false, go: () => {}, stop: () => {} };
  const port = {
    keep: async (_: number, text: string) => void (await later(5), (core.text = text)),
    attachFiles: (_: number, paths: string[]) =>
      new Promise<void>((done, fail) => {
        core.go = () => (core.files.push(...paths), done());
        core.stop = () => fail({ key: 'error-chat-file' });
      }),
    sendDraft: async (_: number, text: string) => {
      if (core.refuse) throw { key: 'error-chat-blank' };
      core.sent.push([text, ...core.files].join(' '));
      [core.text, core.files] = ['', []];
    },
  };
  const draft = new Draft(1, port, ({ key }: { key: string }) => core.errors.push(key));
  const type = (text: string) => {
    draft.text = text;
    draft.touch();
  };
  return { core, draft, type, written: () => written(1) };
}

test('打った文は、落ち着いたら書き留め、送ると空になる', async () => {
  const { core, draft, type } = await desk();
  type('あ');
  type('あい');
  assert.equal(core.text, '');
  await later(400);
  assert.equal(core.text, 'あい');
  assert.equal(await draft.send(), true);
  assert.deepEqual([core.sent, core.text, draft.text], [['あい'], '', '']);
});

test('画像の変換を待つ間に打った続きは、送った後に残る', async () => {
  const { core, draft, type, written } = await desk();
  void draft.addFiles(['a.png']);
  type('見て');
  const sending = draft.send();
  assert.deepEqual([draft.text, draft.adding, draft.sending], ['', 1, true]);
  // 待つ間にアプリが終わっても、文は残る
  await later(20);
  assert.equal(core.text, '見て');
  type('次は');
  await later(400);
  core.go();
  assert.equal(await sending, true);
  await written();
  assert.deepEqual([core.sent, core.text, draft.text, draft.sending], [['見て a.png'], '次は', '次は', false]);
});

test('付けられなかったものがあれば、送らずに戻す。送れなかったときも、打った続きは後ろに残る', async () => {
  const { core, draft, type } = await desk();
  void draft.addFiles(['none']);
  type('見て');
  const sending = draft.send();
  type('次は');
  await later(20);
  core.stop();
  assert.equal(await sending, false);
  assert.deepEqual([core.sent, draft.text, core.errors], [[], '見て\n次は', ['error-chat-file']]);
  // 失敗は、もう見えている。次は送る
  core.refuse = true;
  assert.equal(await draft.send(), false);
  assert.deepEqual([draft.text, core.errors.at(-1)], ['見て\n次は', 'error-chat-blank']);
  core.refuse = false;
  assert.equal(await draft.send(), true);
  assert.deepEqual(core.sent, ['見て\n次は']);
});

test('取っておくと空になり、戻すと今のものと入れ替わる。できなければ、文は戻る', async () => {
  const { Draft } = await vite.ssrLoadModule('/src/app/draft.svelte.ts');
  const shelf: string[] = [];
  const calls: string[] = [];
  let refuse = false;
  async function answer<T>(value: T): Promise<T> {
    await later(5);
    if (refuse) throw { key: 'no' };
    return value;
  }
  const port = {
    keep: async (_: number, text: string) => void calls.push(`keep ${text}`),
    shelve: (_: number, text: string) => (shelf.push(text), answer(undefined)),
    unshelve: (_: number, at: number, text: string) => answer(shelf.splice(at, 1, text)[0]),
  };
  const errors: string[] = [];
  const draft = new Draft(9, port, ({ key }: { key: string }) => errors.push(key));
  draft.start('');
  draft.text = '長い相談';
  const shelving = draft.shelve();
  // 待つ間に打ったものは、残る
  draft.text = '今の';
  await shelving;
  assert.deepEqual([draft.text, shelf, calls], ['今の', ['長い相談'], ['keep 長い相談']]);
  await draft.unshelve(0);
  assert.deepEqual([draft.text, shelf], ['長い相談', ['今の']]);
  refuse = true;
  await draft.shelve();
  assert.deepEqual([draft.text, errors], ['長い相談', ['no']]);
  draft.flush();
});

test('呼び出した指示は、新しいほうから順にたどり、続きは、たどるときに読む', async () => {
  const { Recall } = await vite.ssrLoadModule('/src/features/chat/recall.ts');
  const all = ['1', '2', '2', '', '3'].map((text, i) => ({ number: i + 1, item: { type: 'user', text } }));
  const asked: number[] = [];
  const recall = new Recall(async (before: number) => (asked.push(before), all.filter(({ number }) => number < before).slice(-2)));
  const walk = async (...ups: boolean[]) => {
    const seen = [];
    for (const up of ups) seen.push(await recall.step(up));
    return seen;
  };
  assert.deepEqual(await walk(true, true, true, true), ['3', '2', '1', null]);
  assert.ok(recall.shows('1') && !recall.shows('2'));
  assert.deepEqual(await walk(false, false, false, false), ['2', '3', '', null]);
  assert.equal(asked.length, 4);
  recall.reset();
  assert.deepEqual(await walk(true), ['3']);
});

test('候補は、名前の一部で絞る。閉じた後も、次の指示ではまた出る', async () => {
  const { Suggestions } = await vite.ssrLoadModule('/src/features/chat/suggestions.svelte.ts');
  const commands = ['session-cleanup', 'review', 'goal', 'code-review'].map((name) => ({ name, detail: 'clear', hint: '' }));
  let closed = 0;
  const files = { find: async (query: string) => ({ paths: query ? ['src/login.ts', 'src/日本 語/a.md', ...(query === 'メ' ? ['メモ.md'] : [])] : [], more: false }), close: () => closed++ };
  const list = new Suggestions(() => commands, files);
  const labels = () => list.rows.map(({ label }: { label: string }) => label);
  const look = (text: string) => list.look(text, text.length);
  look('/rev');
  assert.deepEqual(labels(), ['/review', '/code-review']);
  assert.equal(list.isTyped('/rev'), false);
  look('/review');
  assert.equal(list.isTyped('/review'), true);
  // 一覧に無いコマンドを、別のものに替えない
  look('/clear');
  assert.deepEqual(labels(), []);
  look('/re');
  list.dismiss();
  look('/rev');
  assert.deepEqual(labels(), []);
  list.close();
  look('/');
  assert.equal(labels().length, 4);

  look('直して @日');
  await later();
  assert.deepEqual(labels(), ['日本 語/', 'login.ts', 'a.md']);
  assert.deepEqual(list.pick(list.rows[0]), { from: 4, to: 6, text: '@"src/日本 語/"' });
  list.move(-1);
  assert.deepEqual([list.at, closed], [2, 0]);
  // 一番上にあるものは、場所の欄が空
  assert.deepEqual(list.rows.map(({ detail }: { detail: string }) => detail), ['src', 'src', 'src/日本 語']);
  look('直して @メ');
  await later();
  assert.deepEqual(list.rows.map(({ detail }: { detail: string }) => detail), ['src', 'src/日本 語', '']);
  look('直して @日本 ');
  assert.deepEqual([labels(), closed], [[], 1]);

  // ほかの会話も、題で指せる
  const chats = [{ chat: 1, title: 'ログインを直す', updated: 1 }, { chat: 2, title: 'ログの見方', updated: 2 }];
  const both = new Suggestions(() => commands, files, async () => chats);
  const seen = async (text: string) => {
    both.look(text, text.length);
    await later(1);
    return both.rows.map(({ label, chat }: { label: string; chat?: number }) => (chat ? `${label} ${chat}` : label));
  };
  assert.deepEqual(await seen('@ログイン'), ['ログインを直す 1', 'login.ts', 'a.md']);
  assert.deepEqual(await seen('@'), ['ログの見方 2', 'ログインを直す 1']);
});
