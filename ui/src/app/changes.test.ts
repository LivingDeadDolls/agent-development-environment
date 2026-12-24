import assert from 'node:assert/strict';
import { after, test } from 'node:test';
import { fileURLToPath } from 'node:url';
import { createServer } from 'vite';
import type { ChangedFile } from '../domain/changes.ts';

// ほかの試験と同時に動くので、キャッシュを分ける
const vite = await createServer({ root: fileURLToPath(new URL('../..', import.meta.url)), cacheDir: 'node_modules/.vite-changes-test', server: { middlewareMode: true, ws: false }, appType: 'custom', logLevel: 'error' });
after(() => vite.close());
// 見えている窓のふり
Object.assign(globalThis, { document: Object.assign(new EventTarget(), { hidden: false }) });

const file = (path: string, more: Partial<ChangedFile> = {}): ChangedFile => ({ area: 'unstaged', path, old: null, kind: 'changed', added: 1, deleted: 0, submodule: false, sides: null, ...more });
const settled = () => new Promise((done) => setTimeout(done, 20));

/** 頼まれたことを覚える、偽の口。changed を呼ぶと、外で変わったことになる。 */
async function place(files: ChangedFile[] = [file('a')]) {
  const { ChangeStore } = await vite.ssrLoadModule('/src/app/changes.svelte.ts');
  const { DiffStore } = await vite.ssrLoadModule('/src/app/diffs.svelte.ts');
  const asked: unknown[] = [];
  const state = { files, next: 'commit-all' as string | null, from: 'index' as unknown, version: '1', fails: null as { key: string } | null };
  const port = {
    read: async () => (asked.push('read'), { prefix: 'web/', files: state.files, next: state.next, staged: 's1' }),
    files: async () => ({ from: state.from, to: 'work', files: state.files, more: 0 }),
    patches: async (_task: number, _from: unknown, _to: unknown, all: ChangedFile[]) => (asked.push(all.map(({ path }) => path)), all.map(() => ({ hunks: [], binary: false, cut: false, modes: null, version: state.version }))),
    text: async () => '1\n2\n',
    message: async () => 'before',
    act: async (_task: number, act: { do: string }) => {
      asked.push(act);
      if (state.fails) throw state.fails;
      return act.do === 'discard' ? 'kept' : null;
    },
  };
  let changed: (paths: string[] | null) => void = () => {};
  const watching = { on: false };
  const store = new ChangeStore(port, { follow: (_task: number, act: typeof changed) => ((changed = act), (watching.on = true), () => (watching.on = false)) });
  return { changes: store.of(1), diffs: new DiffStore(port, () => true), asked, state, watching, changed: (paths: string[] | null) => changed(paths) };
}

test('見ている間だけ git に聞き、続けて変わっても、間を空ける', async () => {
  const { changes, asked, watching, changed } = await place();
  const stop = changes.follow();
  const again = changes.follow();
  await settled();
  assert.deepEqual([asked, watching.on], [['read'], true]);
  for (const path of ['a', 'b', 'c']) changed([path]);
  await settled();
  assert.equal(asked.length, 1, '空けている間');
  stop();
  assert.ok(watching.on, 'もう 1 つの画面が見ている');
  again();
  assert.ok(!watching.on);
  await new Promise((done) => setTimeout(done, 1700));
  assert.equal(asked.length, 1, '見ていなければ、聞かない');
});

test('コミットは、見ていたステージの印を渡し、できなければメッセージを残す', async () => {
  const { changes, asked, state } = await place();
  await changes.load();
  changes.message = ' ';
  await changes.commit();
  assert.ok(!asked.some((one) => typeof one === 'object'), '空のメッセージでは、何もしない');
  changes.message = 'first';
  state.fails = { key: 'error-change-failed' };
  await changes.commit();
  assert.deepEqual([changes.message, changes.failure?.key, changes.busy], ['first', 'error-change-failed', null]);
  state.fails = { key: 'error-change-stopped' };
  await changes.commit();
  assert.deepEqual([changes.message, changes.failure], ['first', null], '自分でやめたものは、失敗として見せない');
  state.fails = null;
  await changes.commit();
  assert.deepEqual(asked.at(-2), { do: 'commit', message: 'first', staged: null, amend: false });
  assert.equal(changes.message, '');
  state.next = 'commit';
  await changes.load();
  changes.message = 'second';
  await changes.commit();
  assert.equal((asked.at(-2) as { staged: string }).staged, 's1');
});

test('直前のコミットの修正は、前のメッセージから始まり、ほかの変更を巻き込まない', async () => {
  const { changes, asked } = await place();
  await changes.load();
  await changes.amend();
  assert.deepEqual([changes.message, changes.amending], ['before', true]);
  changes.keep();
  assert.deepEqual([changes.message, changes.amending], ['', false]);
  await changes.amend();
  changes.message = 'after';
  await changes.commit();
  assert.deepEqual(asked.at(-2), { do: 'commit', message: 'after', staged: 's1', amend: true });
  assert.ok(!changes.amending);
});

test('破棄したばかりのものは、次の操作まで、元に戻せる', async () => {
  const { changes, asked } = await place();
  await changes.discard(['a'], 1);
  assert.deepEqual(changes.discarded, { id: 'kept', count: 1 });
  await changes.restore();
  assert.deepEqual([asked.at(-2), changes.discarded], [{ do: 'restore', id: 'kept' }, null]);
});

test('差分は、見えたものだけをまとめて読み、書き換えられたものだけを読み直す', async () => {
  const { diffs, asked, state } = await place([file('a'), file('src/b'), file('c')]);
  const view = diffs.of(1, { kind: 'unstaged' });
  await view.load(null);
  const [a, b, c] = view.files;
  await Promise.all([view.want(a), view.want(b)]);
  assert.deepEqual(asked, [['a', 'src/b']]);
  assert.deepEqual([a.stale, b.stale, c.stale], [false, false, true]);
  const patch = b.patch;
  a.folded = true;
  // フォルダで知らされることもある
  await view.load(new Set(['src']));
  assert.deepEqual(view.files.map((one: { stale: boolean }) => one.stale), [false, true, true]);
  assert.ok(view.files[0] === a && a.folded, '折りたたんだまま');
  await view.want(b);
  assert.equal(b.patch, patch, '同じ中身なら、描き直さない');
  state.from = { tree: '1' };
  await view.load(new Set());
  assert.ok(view.files.every((one: { stale: boolean }) => one.stale), '比べる相手が変わった');
  await view.open(a, { from: 1, to: 2 });
  assert.deepEqual([a.text, a.opened], [['1', '2'], [{ from: 1, to: 2 }]]);
  assert.equal(diffs.of(1, { kind: 'unstaged' }), view);
  assert.notEqual(diffs.of(1, { kind: 'staged' }), view);
});
