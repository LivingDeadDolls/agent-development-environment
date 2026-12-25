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
  const state = { branch: 'main', offline: null as object | null, fetches: 0, base: null as object | null, files, head: 'h1', next: 'commit-all' as string | null, from: 'index' as unknown, version: '1', text: '1\n2\n' as string | null, spaces: true, fails: null as { key: string } | null, writing: null as Promise<void> | null, inside: { all: [] as string[], chosen: '' } };
  const port = {
    inside: async () => state.inside,
    choose: async (_task: number, path: string) => void asked.push({ choose: path }),
    read: async () => (asked.push('read'), { prefix: 'web/', files: state.files, branch: state.branch, head: state.head, base: state.base, next: state.next, staged: 's1' }),
    files: async (_task: number, scope: { kind: string }) => (scope?.kind === 'committed' && asked.push('committed'), { from: state.from, to: 'work', files: state.files, more: 0 }),
    history: (_task: number, all: boolean, most: number) => (asked.push([all, most]), new Promise((done) => setTimeout(() => done({ head: state.head, branch: null, commits: [], more: true }), 5))),
    patches: async (_task: number, _from: unknown, _to: unknown, all: ChangedFile[]) => (asked.push(all.map(({ path }) => path)), all.map(() => ({ hunks: [], binary: false, cut: false, modes: null, version: state.version }))),
    text: async () => state.text,
    fetchBehind: async () => (state.fetches++, state.offline ? Promise.reject(state.offline) : undefined),
    message: async (_task: number, commit: string) => `before ${commit}`,
    write: async () => (asked.push('write'), await state.writing, 'written\n\nbody'),
    branchName: async (_task: number, title: string) => (await state.writing, `fix/${title}`),
    stop: async () => void asked.push('stop'),
    act: async (_task: number, act: { do: string; name?: string }) => {
      asked.push(act);
      if (state.fails) throw state.fails;
      if (act.do === 'branch') state.branch = act.name!;
      return act.do === 'discard' ? 'kept' : null;
    },
  };
  let changed: (paths: string[] | null) => void = () => {};
  const watching = { on: false };
  const kept: string[] = [];
  const store = new ChangeStore(port, { follow: (_task: number, act: typeof changed) => ((changed = act), (watching.on = true), () => (watching.on = false)) }, (_task: number, draft: string) => kept.push(draft));
  return { changes: store.of(1), diffs: new DiffStore(port, () => state.spaces), asked, state, kept, watching, changed: (paths: string[] | null) => changed(paths) };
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

test('裏で取ってくるのは、見ている間だけで、できなければ、しばらく空ける', async () => {
  const { changes, state } = await place();
  const look = async () => {
    const stop = changes.follow();
    await settled();
    stop();
  };
  await changes.load();
  assert.equal(state.fetches, 0, '見ていない');
  // 頼まれた操作のためにやめただけなら、また取ってくる
  state.offline = { key: 'error-change-stopped' };
  await look();
  state.offline = { key: 'error-change-failed' };
  await look();
  await look();
  assert.equal(state.fetches, 2);
  const { now } = Date;
  Date.now = () => now() + 16 * 60 * 1000;
  await look();
  Date.now = now;
  assert.equal(state.fetches, 3);
});

test('ほかの操作の途中に、窓から頼まれたものは、断る', async () => {
  const { changes, asked, state } = await place();
  let done = () => {};
  state.writing = new Promise((end) => (done = end));
  const writing = changes.write();
  await assert.rejects(changes.must({ do: 'switch', branch: 'a', remote: false }), { key: 'error-change-busy' });
  assert.ok(!asked.some((one) => typeof one === 'object'));
  done();
  await writing;
});

test('コミットした分は、先端か起点が変わったときだけ読む', async () => {
  const { changes, asked, state } = await place();
  await changes.load();
  assert.deepEqual([asked, changes.committed], [['read'], []], '起点から進んでいない');
  state.base = { name: 'main', ahead: 1, behind: 0 };
  await changes.load();
  await changes.load();
  assert.deepEqual([asked.filter((one) => one === 'committed').length, changes.committed.length], [1, 1]);
  state.head = 'h2';
  await changes.load();
  assert.equal(asked.filter((one) => one === 'committed').length, 2);
  state.base = null;
  await changes.load();
  assert.deepEqual(changes.committed, []);
});

test('履歴は、読んでいる間に何度頼まれても、終わってから 1 度だけ読み直す', async () => {
  const { changes, asked } = await place();
  const { history } = changes;
  const first = history.load(false);
  for (const all of [false, false, true]) void history.load(all);
  await first;
  assert.deepEqual([asked, history.now.head], [[[false, 300], [true, 300]], 'h1']);
  await history.more();
  assert.deepEqual(asked.at(-1), [true, 1200]);
});

test('中のリポジトリを替えると、すぐに読み直し、前のものは残さない', async () => {
  const { changes, asked, state, changed } = await place();
  state.inside = { all: ['api', 'web'], chosen: 'api' };
  const stop = changes.follow();
  await settled();
  assert.deepEqual(changes.inside, state.inside);
  changes.current = 'a';
  asked.length = 0;
  const choosing = changes.choose('web');
  await settled();
  await choosing;
  assert.deepEqual([asked, changes.inside.chosen, changes.current], [[{ choose: 'web' }, 'read'], 'web', null]);
  // どのリポジトリのファイルかは、分からない
  changed(['api/a']);
  await changes.load();
  assert.equal(changes.touched, null);
  stop();
});

test('コミットは、見ていたステージの印を渡し、できなければメッセージを残す', async () => {
  const { changes, asked, state, kept } = await place();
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
  assert.deepEqual(asked.at(-2), { do: 'commit', message: 'first', staged: null, amend: null, on: 'main' });
  assert.deepEqual([changes.message, kept], ['', ['']], '保存してある下書きも消す');
  state.next = 'commit';
  await changes.load();
  changes.message = 'second';
  await changes.commit();
  assert.equal((asked.at(-2) as { staged: string }).staged, 's1');
});

test('メッセージは、書いてもらっている間に打ったものを残す', async () => {
  const { changes, state } = await place();
  await changes.load();
  let done = () => {};
  state.writing = new Promise((end) => (done = end));
  const writing = changes.write();
  assert.equal(changes.busy, 'write');
  assert.equal(await changes.write(), false, '続けて頼まない');
  changes.message = 'mine';
  done();
  assert.equal(await writing, false, '欄に入れなかった');
  assert.deepEqual([changes.message, changes.busy], ['mine', null]);
  changes.message = '';
  await changes.write();
  assert.deepEqual([changes.message, changes.written], ['written\n\nbody', 'written\n\nbody']);
  state.writing = Promise.reject({ key: 'error-change-stopped' });
  changes.message = '';
  assert.equal(await changes.write(), false);
  assert.deepEqual([changes.message, changes.failure], ['', null], '自分でやめた');
  state.writing = Promise.reject({ key: 'error-writer-silent' });
  await changes.write();
  assert.equal(changes.failure?.key, 'error-writer-silent');
});

test('コミットしてプッシュは、書いてもらい、ブランチを作ってから行い、できなければそこで止まる', async () => {
  const { changes, asked, state } = await place();
  await changes.load();
  const acts = () => asked.filter((one) => one !== 'read').map((one) => (typeof one === 'string' ? one : (one as { do: string }).do));
  assert.ok(await changes.ship('', 'main'));
  assert.deepEqual(acts(), ['write', 'branch', 'commit', 'push']);
  assert.deepEqual(asked.find((one) => (one as { do: string }).do === 'branch'), { do: 'branch', name: 'fix/written', from: null, switch: true, on: 'main' }, '1 行目から付けた名前');
  asked.length = 0;
  changes.message = 'mine';
  assert.ok(await changes.ship(null, 'fix/written'));
  assert.deepEqual(acts(), ['commit', 'push']);
  asked.length = 0;
  changes.message = 'mine';
  state.fails = { key: 'error-change-failed' };
  assert.equal(await changes.ship('fix/a', 'fix/written'), false);
  assert.deepEqual([acts(), changes.message, changes.tried], [['branch'], 'mine', 'branch']);
});

test('コミットしてプッシュは、やめるか、打ち始めるか、ブランチが切り替わったら、その先へ進まない', async () => {
  const { changes, asked, state } = await place();
  await changes.load();
  const acts = () => asked.flatMap((one) => (typeof one === 'object' && 'do' in one! ? [one.do] : []));
  /** 書いてもらうか、名前を付けてもらうのを待っている間に、何かをする */
  const during = async (branch: string | null, what: () => void) => {
    asked.length = 0;
    let done = () => {};
    state.writing = new Promise((end) => (done = end));
    const shipping = changes.ship(branch, state.branch);
    await settled();
    what();
    done();
    return shipping;
  };
  changes.message = 'mine';
  assert.equal(await during('', () => changes.stop()), false);
  assert.deepEqual([acts(), changes.failure], [[], null], '名前を付けてもらっている間にやめた');
  assert.equal(await during('', () => ((state.branch = 'fix/a'), void changes.load())), false);
  assert.deepEqual([acts(), changes.failure?.key], [[], 'error-change-moved'], 'ほかのブランチからは、作らない');
  asked.length = 0;
  assert.equal(await changes.ship('fix/b', 'main'), false);
  assert.deepEqual([acts(), changes.failure?.key], [[], 'error-change-moved'], '確かめる窓を出している間に、切り替わっていた');

  changes.message = '';
  assert.equal(await during(null, () => (changes.message = '打ちかけ')), false);
  assert.deepEqual([acts(), changes.message], [[], '打ちかけ']);

  changes.message = '';
  assert.equal(await during(null, () => ((state.branch = 'other'), void changes.load())), false);
  assert.deepEqual([acts(), changes.failure?.key], [[], 'error-change-moved']);

  // コミットした後の、読み直しの間
  state.writing = null;
  asked.length = 0;
  changes.message = 'mine';
  const { act } = changes.port;
  changes.port.act = async (task: number, one: { do: string }) => {
    const said = await act(task, one);
    if (one.do === last) queueMicrotask(changes.stop);
    return said;
  };
  let last = 'commit';
  assert.equal(await changes.ship(null, 'other'), false);
  assert.deepEqual(acts(), ['commit']);
  assert.deepEqual((asked.find((one) => (one as { do?: string }).do === 'commit') as { on: string }).on, 'other');
  last = 'push';
  changes.message = 'mine';
  assert.equal(await changes.ship(null, 'other'), false, 'プッシュは済んだが、続きの操作はしない');
  changes.port.act = act;
  changes.message = 'mine';
  assert.ok(await changes.ship(null, 'other'));
  assert.deepEqual(asked.findLast((one) => typeof one === 'object'), { do: 'push', on: 'other' });
});

test('直前のコミットの修正は、前のメッセージから始まり、ほかの変更を巻き込まない', async () => {
  const { changes, asked, state } = await place();
  await changes.load();
  await changes.amend();
  assert.deepEqual([changes.message, changes.amending], ['before h1', true]);
  changes.keep();
  assert.deepEqual([changes.message, changes.amending], ['', false]);
  await changes.amend();
  changes.message = 'after';
  // 直している間に、エージェントがコミットした
  state.head = 'h2';
  await changes.load();
  await changes.commit();
  assert.deepEqual(asked.at(-2), { do: 'commit', message: 'after', staged: 's1', amend: 'h1', on: 'main' });
  assert.ok(!changes.amending);
});

test('破棄したばかりのものは、次の操作まで、元に戻せる', async () => {
  const { changes, asked } = await place();
  await changes.discard(['a']);
  assert.deepEqual(changes.discarded, { id: 'kept', count: 1 });
  await changes.restore();
  assert.deepEqual([asked.at(-2), changes.discarded], [{ do: 'restore', id: 'kept' }, null]);
});

test('レビューの記録は、先に頼んだ読み直しが後から届いても、付けた印を消さない', async () => {
  const { ReviewStore } = await vite.ssrLoadModule('/src/app/reviews.svelte.ts');
  const answers: ((viewed: string[]) => void)[] = [];
  const read = () => new Promise((done) => answers.push((viewed) => done({ base: null, branch: null, draft: '', viewed, notes: [] })));
  const store = new ReviewStore({ read, act: async () => null }, () => {});
  const review = store.of(1);
  answers.shift()!([]);
  await review.ready;
  store.changed(1);
  const marking = review.act({ do: 'view', version: '1', on: true });
  await settled();
  const [before, after] = answers;
  after!(['1']);
  await marking;
  before!([]);
  await settled();
  assert.deepEqual(review.now.viewed, ['1']);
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

test('メモを書いている間は、差分もメモの行も動かさず、書きかけのある差分は捨てない', async () => {
  const { diffs, asked, state } = await place([file('a'), file('new', { area: 'untracked', kind: 'added' })]);
  const view = diffs.of(1, { kind: 'uncommitted' });
  const review = { now: { notes: [{ id: 1 }] }, port: { places: async () => ({ 1: [state.version === '1' ? 5 : 9, 9] }) } };
  await view.load(null);
  const [a, fresh] = view.files;
  await view.want(a);
  await view.locate(review);
  assert.deepEqual(a.places, { 1: [5, 9] });
  // 頼んだ後に、書き始めた
  state.version = '2';
  await view.load(null);
  await view.locate(review);
  assert.deepEqual([a.places, view.places], [{ 1: [5, 9] }, { 1: [9, 9] }], '差分が古い間は、行も前のまま');
  const asking = view.want(a);
  a.writing = { note: null };
  await asking;
  assert.deepEqual([a.patch.version, a.stale, a.places], ['1', true, { 1: [5, 9] }]);
  a.writing = null;
  await view.want(a);
  assert.deepEqual([a.patch.version, a.places], ['2', { 1: [9, 9] }], '差分と一緒に替わる');

  // ステージしても、書いている所は同じファイルのまま。変更が無くなっても、打ったものは残る
  fresh.writing = { note: null };
  state.files = [file('a'), file('new', { area: 'unstaged', kind: 'added' })];
  await view.load(null);
  assert.equal(view.files[1], fresh);
  state.files = [];
  fresh.words = 'x';
  await view.load(null);
  assert.deepEqual(view.files.map((one: { key: string }) => one.key), ['new']);
  for (let id = 0; id < 20; id++) diffs.of(1, { kind: 'commit', id: `${id}` });
  assert.equal(diffs.of(1, { kind: 'uncommitted' }), view);
  fresh.words = '';
  await view.load(null);
  assert.equal(view.files.length, 0, '空の欄だけなら、残さない');
  fresh.writing = null;
  assert.ok(asked.length);
});

test('濁点の分かれた名前も、見せ方を変えたことも、読み直しに効き、大きすぎるファイルは開かない', async () => {
  const { changes, changed, diffs, state } = await place([file('ガイド.md')]);
  const view = diffs.of(1, { kind: 'commit', id: '1' });
  await view.load(null);
  const [one] = view.files;
  await view.want(one);
  const other = diffs.of(1, { kind: 'uncommitted' });
  await other.load(null);
  await other.want(other.files[0]);
  const stop = changes.follow();
  await changes.load();
  // Finder で作った名前は、分かれたまま知らされる。作業フォルダは、リポジトリの中の web/
  changed(['ガイド.md'.normalize('NFD')]);
  await changes.load();
  assert.deepEqual([...changes.touched], ['web/ガイド.md']);
  changed(['a', '.git']);
  await changes.load();
  assert.equal(changes.touched, null, '外の変更は、どれか分からない');
  stop();
  await other.load(new Set(['ガイド.md']));
  assert.ok(other.files[0].stale);
  // ほかの範囲を見ている間に、空白だけの違いを隠した
  state.spaces = false;
  await view.load(null);
  assert.ok(one.stale, 'コミットの差分も、読み直す');
  state.text = null;
  await view.open(one, { from: 1, to: 2 });
  assert.deepEqual([one.text, one.opened, one.sealed], [null, [], true]);
});
