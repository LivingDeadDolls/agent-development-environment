import assert from 'node:assert/strict';
import { test } from 'node:test';
import { testServer } from '../../scripts/test-server.mjs';
import type { ChangedFile } from '../domain/changes.ts';
import { notesByPath, type Note } from '../domain/review.ts';

const vite = await testServer('changes');
// 見えている窓のふり
Object.assign(globalThis, { document: Object.assign(new EventTarget(), { hidden: false }) });

const file = (path: string, more: Partial<ChangedFile> = {}): ChangedFile => ({ area: 'unstaged', path, old: null, kind: 'changed', added: 1, deleted: 0, submodule: false, sides: null, ...more });
const settled = () => new Promise((done) => setTimeout(done, 20));

/** 頼まれたことを覚える、偽の口。changed を呼ぶと、外で変わったことになる。 */
async function place(files: ChangedFile[] = [file('a')]) {
  const { ChangeStore } = await vite.ssrLoadModule('/src/app/changes.svelte.ts');
  const { DiffStore } = await vite.ssrLoadModule('/src/app/diffs.svelte.ts');
  const asked: unknown[] = [];
  const state = { files, head: 'h1', next: 'commit-all' as string | null, from: 'index' as unknown, version: '1', text: '1\n2\n' as string | null, spaces: true, fails: null as { key: string } | null };
  const port = {
    read: async () => (asked.push('read'), { prefix: 'web/', files: state.files, head: state.head, next: state.next, staged: 's1' }),
    files: async () => ({ from: state.from, to: 'work', files: state.files, more: 0 }),
    patches: async (_task: number, _from: unknown, _to: unknown, all: ChangedFile[]) => (asked.push(all.map(({ path }) => path)), all.map(() => ({ hunks: [], binary: false, cut: false, modes: null, version: state.version }))),
    text: async () => state.text,
    message: async (_task: number, commit: string) => `before ${commit}`,
    commits: async (_task: number, from: string, to: string) => (asked.push({ from, to }), []),
    act: async (_task: number, act: { do: string }) => {
      asked.push(act);
      if (state.fails) throw state.fails;
      return act.do === 'discard' ? 'kept' : null;
    },
  };
  let changed: (paths: string[] | null) => void = () => {};
  const watching = { on: false };
  const kept: string[] = [];
  const store = new ChangeStore(port, { follow: (_task: number, act: typeof changed) => ((changed = act), (watching.on = true), () => (watching.on = false)) }, (_task: number, draft: string) => kept.push(draft));
  return { changes: store.of(1), diffs: new DiffStore(port, () => state.spaces), port, asked, state, kept, watching, changed: (paths: string[] | null) => changed(paths) };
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
  assert.deepEqual(asked.at(-2), { do: 'commit', message: 'first', staged: null, amend: null });
  assert.deepEqual([changes.message, kept], ['', ['']], '保存してある下書きも消す');
  state.next = 'commit';
  await changes.load();
  changes.message = 'second';
  await changes.commit();
  assert.equal((asked.at(-2) as { staged: string }).staged, 's1');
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
  assert.deepEqual(asked.at(-2), { do: 'commit', message: 'after', staged: 's1', amend: 'h1' });
  assert.ok(!changes.amending);
});

test('破棄したばかりのものは、次の操作まで、元に戻せる', async () => {
  const { changes, asked } = await place();
  await changes.discard(['a']);
  assert.deepEqual(changes.discarded, { id: 'kept', count: 1 });
  await changes.restore();
  assert.deepEqual([asked.at(-2), changes.discarded], [{ do: 'restore', id: 'kept' }, null]);
});

test('強制プッシュの確認では、一覧の読み込みも実行も開いたときの送信先と先端に限る', async () => {
  const { changes, asked } = await place();
  await changes.load();
  assert.equal(changes.replacement(), null);
  const upstream = { name: 'fork/main', tip: 'first', behind: 1, rewritten: true, lease: 'before' };
  changes.now = { ...changes.now, upstream };
  const seen = changes.replacement();
  changes.now = { ...changes.now, head: 'h2', upstream: { ...upstream, name: 'origin/main', tip: 'second', behind: 2, lease: 'after' } };
  assert.deepEqual([seen.name, seen.behind, seen.lease], ['fork/main', 1, 'before']);
  await seen.lost();
  assert.deepEqual(asked.at(-1), { from: 'h1', to: 'first' });
  // 画面で更新に気付く前に押した場合でも、古い印を渡して git 側で断れる。
  seen.run();
  assert.deepEqual(asked.at(-1), { do: 'replace', tip: 'first', lease: 'before' });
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

test('差分を開くとき、一覧を 1 度だけ読んで指定のファイルへ移り、再選択では一覧を更新する', async () => {
  const { diffs, port, state } = await place();
  const view = diffs.of(1, { kind: 'unstaged' });
  const files = port.files;
  let count = 0;
  port.files = () => (++count, files());
  const { signal } = new AbortController();
  const a = await view.select('a', signal);
  assert.equal(a.file.path, 'a');
  assert.equal(count, 1);
  assert.equal(await view.select('a', signal), a);
  assert.equal(count, 2);
  state.files = [file('b')];
  assert.equal((await view.select('b', signal)).file.path, 'b');
  assert.equal(count, 3);
});

test('一覧が読めなかったときと、対象のファイルがまだ無いときは、1 度だけ読み直す', async () => {
  const { diffs, port, state } = await place();
  const view = diffs.of(1, { kind: 'unstaged' });
  const files = port.files;
  let count = 0;
  port.files = async () => {
    if (++count === 1) throw { key: 'error-change-failed' };
    if (count === 4) state.files = [file('b')];
    return files();
  };
  const { signal } = new AbortController();
  assert.equal((await view.select('a', signal)).file.path, 'a');
  assert.equal(view.error, null);
  assert.equal(count, 2);
  assert.equal((await view.select('b', signal)).file.path, 'b');
  assert.equal(count, 4);
  assert.equal(await view.select('missing', signal), undefined);
  assert.equal(count, 6);
});

test('一覧の取得に失敗して画面から消えたファイルは、一覧が復旧してから選ぶ', async () => {
  const { diffs, port } = await place();
  const view = diffs.of(1, { kind: 'unstaged' });
  const files = port.files;
  await view.load(null);
  port.files = async () => {
    throw { key: 'error-change-failed' };
  };
  await view.load(null);
  assert.ok(view.error);
  const { signal } = new AbortController();
  assert.equal(await view.select('a', signal), undefined, '古い一覧だけで移動しない');
  port.files = files;
  assert.equal((await view.select('a', signal)).file.path, 'a');
  assert.equal(view.error, null);
});

/** 最初の一覧だけ、要求したときの内容を後から返す。 */
async function delayedListing() {
  const { diffs, port, state } = await place();
  const view = diffs.of(1, { kind: 'unstaged' });
  const files = port.files;
  const first = await files();
  const pending = Promise.withResolvers<typeof first>();
  let count = 0;
  port.files = () => (++count === 1 ? pending.promise : files());
  return { view, state, release: () => pending.resolve(first), count: () => count };
}

test('差分の一覧を待つ間に作業フォルダが変わったら、通知で読み直した一覧を使う', async () => {
  const { view, state, release, count } = await delayedListing();
  const selected = view.select('a', new AbortController().signal);
  state.files = [file('b')];
  const updated = view.load(new Set(['a', 'b']));
  release();
  await updated;
  assert.equal(await selected, undefined, '変更が無くなったファイルに移動しない');
  assert.equal(view.files[0].file.path, 'b');
  assert.equal(count(), 2);
});

test('差分の一覧を待つ間に選び直したら、前の選択で移動も再試行もしない', async () => {
  for (const path of ['a', 'missing']) {
    const { view, state, release, count } = await delayedListing();
    const old = new AbortController();
    const before = view.select(path, old.signal);
    await Promise.resolve();
    old.abort();
    state.files = [file('b')];
    const next = view.select('b', new AbortController().signal);
    release();
    assert.equal(await before, undefined);
    assert.equal((await next).file.path, 'b');
    assert.equal(count(), 2);
  }
});

test('コミットを開き直すときは、失敗した一覧を再取得し、成功した一覧を使い回す', async () => {
  const { diffs, port } = await place();
  const files = port.files;
  let count = 0;
  port.files = async () => {
    if (++count === 1) throw { key: 'error-change-failed' };
    return files();
  };
  const open = () => diffs.of(1, { kind: 'commit', id: 'abc' });
  await open().load(null);
  assert.equal(open().error.key, 'error-change-failed');
  await open().load(null);
  assert.equal(open().error, null);
  assert.equal(open().files[0].file.path, 'a');
  await open().load(null);
  assert.equal(count, 2);
});

test('差分の再取得が失敗したら前の内容を隠し、同じ版が読めたら失敗表示も消す', async () => {
  const { diffs, port } = await place();
  const view = diffs.of(1, { kind: 'uncommitted' });
  await view.load(null);
  const [a] = view.files;
  const patches = port.patches;
  await view.want(a);
  await view.open(a, { from: 1, to: 2 });
  assert.equal(a.patch.version, '1');
  port.patches = async () => [];
  await view.load(null);
  await view.want(a);
  assert.deepEqual([a.patch, a.text, a.failed], [null, null, true]);
  port.patches = patches;
  await view.load(new Set());
  assert.ok(a.stale);
  await view.want(a);
  assert.deepEqual([a.patch.version, a.failed], ['1', false]);
  await settled();
  assert.deepEqual(a.text, ['1', '2'], '開いていた行を戻す');
});

test('開いた行を読み終える前に差分が替わっても、新しい差分に古い本文を混ぜない', async () => {
  const { diffs, port, state } = await place();
  const view = diffs.of(1, { kind: 'uncommitted' });
  await view.load(null);
  const [a] = view.files;
  await view.want(a);
  await view.open(a, { from: 1, to: 2 });
  const pending = Promise.withResolvers<string>();
  port.text = () => pending.promise;
  state.version = '2';
  await view.load(null);
  await view.want(a);
  assert.equal(a.text, null);
  port.text = async () => 'new';
  state.version = '3';
  await view.load(null);
  await view.want(a);
  pending.resolve('old');
  await settled();
  assert.deepEqual(a.text, ['new']);
});

test('削除や未追跡の印と同じ文字で始まる名前があっても、別の差分のまま読み直す', async () => {
  const { diffs, state } = await place([file('a', { area: 'staged', kind: 'deleted' }), file('-a'), file('b', { area: 'untracked' }), file('?b')]);
  const view = diffs.of(1, { kind: 'uncommitted' });
  await view.load(null);
  const before = [...view.files];
  assert.equal(new Set(before.map((one) => one.key)).size, 4);
  state.files = state.files.toReversed();
  await view.load(null);
  before.reverse().forEach((one, i) => assert.equal(view.files[i], one));
});

test('改名の前後のメモを一覧順に出し、濁点の違いだけなら二重に出さない', () => {
  const path = 'ガイド.md';
  const old = 'ブック.md';
  const at = (id: number, path: string, old = false): Note => ({ id, path, old, from: 1, to: 1, quote: '', before: [], after: [], text: '', sent: null });
  const notes = [at(9, old), at(3, path.normalize('NFD')), at(7, old.normalize('NFD'), true), at(4, path, true), at(1, 'other')];
  const forFile = notesByPath(notes);
  const renamed = file(path, { kind: 'renamed', old: old.normalize('NFD') });
  assert.deepEqual(forFile(renamed, null), notes.slice(0, 4));
  assert.deepEqual(forFile(renamed, {}), []);
  assert.deepEqual(forFile(renamed, { 9: null, 3: [1, 1], 7: [2, 2] }), [notes[1], notes[2]]);
  assert.deepEqual(forFile(renamed, { 9: [3, 3], 7: null }), [notes[0]], '行が変わったら、今の差分で絞り直す');
  for (const other of [file(path), file(path, { kind: 'copied', old }), file(path, { kind: 'renamed', old: path }), file(path, { kind: 'renamed', old: path.normalize('NFD') })]) {
    assert.deepEqual(forFile(other, null), [notes[1], notes[3]]);
  }
  assert.deepEqual(forFile(file('new', { kind: 'renamed', old }), null), [notes[0], notes[2]]);
  const repeated = [notes[1], notes[0], notes[1]];
  assert.deepEqual(notesByPath(repeated)(renamed, null), repeated, '元の一覧にある重複は残す');
});

test('同じパスと番号のメモでも、読み直す前や別のタスクのものは混ざらない', async () => {
  const { ReviewStore } = await vite.ssrLoadModule('/src/app/reviews.svelte.ts');
  const a = file('a');
  const other = [{ id: 1, path: 'a', text: 'other' }];
  let notes: typeof other = [];
  const store = new ReviewStore({ read: async (task: number) => ({ notes: task === 1 ? notes : other }) }, assert.fail);
  const first = store.of(1);
  const second = store.of(2);
  await Promise.all([first.ready, second.ready]);
  assert.deepEqual(first.notesFor(a, null), []);
  assert.deepEqual(second.notesFor(a, null), other);
  notes = [{ id: 1, path: 'a', text: 'first' }];
  await first.load();
  assert.deepEqual(store.of(1).notesFor(a, null), notes);
  assert.equal(store.of(1).notesFor, first.notesFor, '同じ記録を見ている間は、振り分けたものを共有する');
  notes = [{ id: 1, path: 'b', text: 'edited' }];
  await first.load();
  assert.deepEqual(first.notesFor(a, null), []);
  assert.deepEqual(first.notesFor(file('b'), null), notes);
  assert.deepEqual(store.of(2).notesFor(a, null), other);
  notes = [];
  await first.load();
  assert.deepEqual(store.of(1).notesFor(file('b'), null), []);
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
  const { changes, changed, diffs, state } = await place([file('web/ガイド.md'.normalize('NFD'))]);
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
  assert.equal(other.files[0].stale, false);
  await other.load(changes.touched);
  assert.ok(other.files[0].stale);
  changed(['a', '.git']);
  await changes.load();
  assert.equal(changes.touched, null, '外の変更は、どれか分からない');
  stop();
  // ほかの範囲を見ている間に、空白だけの違いを隠した
  state.spaces = false;
  await view.load(null);
  assert.ok(one.stale, 'コミットの差分も、読み直す');
  state.text = null;
  await view.open(one, { from: 1, to: 2 });
  assert.deepEqual([one.text, one.opened, one.sealed], [null, [], true]);
});
