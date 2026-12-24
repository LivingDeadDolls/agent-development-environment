import assert from 'node:assert/strict';
import { after, test } from 'node:test';
import { fileURLToPath } from 'node:url';
import { createServer } from 'vite';

// ほかの試験と同時に動くので、キャッシュを分ける
const vite = await createServer({ root: fileURLToPath(new URL('../..', import.meta.url)), cacheDir: 'node_modules/.vite-documents-test', server: { middlewareMode: true, ws: false }, appType: 'custom', logLevel: 'error' });
after(() => vite.close());
Object.assign(globalThis, { window: globalThis });

const FORMAT = { encoding: 'UTF-8', bom: false, crlf: false };
const pause = (ms = 0) => new Promise((done) => setTimeout(done, ms));

/** ディスクと、書き留めた直しのふり。版は、中身そのもの。 */
async function open(texts: Record<string, string | null>, editor: object = { autosave: false }) {
  const { Documents } = await vite.ssrLoadModule('/src/app/documents.svelte.ts');
  const drafts: Record<string, { path: string; text: string; format: object; version: string }> = {};
  const refuse = (key: string) => Promise.reject({ key });
  const port = {
    read: async (_: number, path: string) => {
      const text = texts[path];
      return text === null || text === undefined ? refuse('error-file-missing') : { text, format: FORMAT, version: `v:${text}`, size: 1, locked: null };
    },
    save: async (_: number, path: string, text: string, __: object, base: string | null) => {
      const now = texts[path];
      if (now === null || now === undefined ? base !== null : base === null) return refuse(base === null ? 'error-file-taken' : 'error-file-missing');
      if (base !== null && base !== `v:${now}`) return refuse('error-file-changed');
      texts[path] = text;
      return `v:${text}`;
    },
    draft: async (_: number, path: string) => drafts[path] ?? null,
    draftPaths: async () => Object.keys(drafts),
    keepDraft: async (_: number, path: string, draft: (typeof drafts)[string] | null) => void (draft ? (drafts[path] = draft) : delete drafts[path]),
    unsaved: async () => Object.keys(drafts),
  };
  const documents = new Documents(port, () => editor);
  /** 画面のふり。edit は、利用者が直すこと */
  const view = (file: { show: (view: object) => () => void; text: string; edited: () => void }) => {
    let text = file.text;
    const own = { text: () => text, replace: (next: string) => void (text = next) };
    const hide = file.show(own);
    return { hide, text: () => text, edit: (next: string) => ((text = next), file.edited()) };
  };
  const ready = async (path: string) => {
    const file = documents.open(1, path);
    await file.settle();
    return file;
  };
  return { documents, texts, drafts, view, ready };
}

test('直していなければ、外での書き換えにそろえ、直していれば、上書きせずに聞く', async () => {
  const { texts, view, ready } = await open({ a: 'one' });
  const file = await ready('a');
  const screen = view(file);
  texts.a = 'agent';
  await file.check();
  assert.deepEqual([screen.text(), file.dirty, file.conflict], ['agent', false, null]);

  screen.edit('mine');
  texts.a = 'agent 2';
  await file.save();
  assert.deepEqual([texts.a, screen.text(), file.conflict, file.dirty], ['agent 2', 'mine', 'changed', true]);
  // 決めるまで、保存しない
  await file.save();
  assert.equal(texts.a, 'agent 2');
  await file.overwrite();
  assert.deepEqual([texts.a, file.conflict, file.dirty], ['mine', null, false]);

  screen.edit('mine 2');
  texts.a = 'agent 3';
  await file.check();
  // 決めている間に、また書き換えられても、上書きしない
  texts.a = 'agent 4';
  await file.overwrite();
  assert.deepEqual([texts.a, file.conflict], ['agent 4', 'changed']);
  await file.reload();
  assert.deepEqual([screen.text(), file.dirty, file.conflict], ['agent 4', false, null]);
});

test('見比べた後の保存は、見比べた相手だけを上書きする', async () => {
  const { texts, view, ready } = await open({ a: 'one' });
  const file = await ready('a');
  const screen = view(file);
  screen.edit('mine');
  texts.a = 'agent';
  await file.check();
  file.compare();
  assert.deepEqual([file.against, file.conflict, screen.text()], ['agent', null, 'mine']);
  texts.a = 'agent 2';
  await file.save();
  assert.deepEqual([texts.a, file.conflict], ['agent 2', 'changed'], '見比べている間に、また変わった');
  file.compare();
  await file.save();
  assert.deepEqual([texts.a, file.against, file.dirty], ['mine', null, false]);
});

test('エージェントが同じ直しをしていたら、ぶつかったことにしない', async () => {
  const { texts, drafts, view, ready } = await open({ a: 'one' });
  const file = await ready('a');
  view(file).edit('same');
  await file.settle();
  assert.deepEqual(Object.keys(drafts), ['a']);
  texts.a = 'same';
  await file.check();
  assert.deepEqual([file.dirty, file.conflict, drafts], [false, null, {}]);
});

test('消されたファイルは、黙って作り直さない', async () => {
  const { texts, view, ready } = await open({ a: 'one' });
  const file = await ready('a');
  const screen = view(file);
  screen.edit('mine');
  texts.a = null;
  await file.save();
  assert.deepEqual([texts.a, file.conflict, screen.text()], [null, 'gone', 'mine']);
  await file.overwrite();
  assert.deepEqual([texts.a, file.conflict, file.dirty], ['mine', null, false]);
  texts.a = null;
  await file.check();
  assert.equal(file.conflict, 'gone');
  texts.a = 'mine';
  await file.check();
  assert.equal(file.conflict, null, '元に戻った');
});

test('保存していない直しは、別のタブに移っても、アプリを開き直しても残る', async () => {
  const { documents, texts, drafts, view, ready } = await open({ a: 'one', b: 'two' });
  const file = await ready('a');
  const screen = view(file);
  screen.edit('mine');
  screen.hide();
  assert.deepEqual([file.text, documents.isDirty(1, 'a')], ['mine', true]);
  await documents.settle(1);

  // 開き直した
  const again = await open(texts);
  Object.assign(again.drafts, drafts);
  await again.documents.loadDrafts(1);
  assert.deepEqual([again.documents.isDirty(1, 'a'), again.documents.isDirty(1, 'b')], [true, false], '読む前から、印が出る');
  const next = await again.ready('a');
  assert.deepEqual([next.text, next.dirty, next.conflict], ['mine', true, null]);
  await next.save();
  assert.deepEqual([texts.a, again.drafts.a === undefined || next.dirty === false], ['mine', true]);

  // 閉じている間に、外で書き換えられていた・消されていた
  for (const [now, conflict] of [['agent', 'changed'], [null, 'gone']] as const) {
    const late = await open({ ...texts, a: now });
    Object.assign(late.drafts, drafts);
    const found = await late.ready('a');
    assert.deepEqual([found.text, found.conflict, found.dirty], ['mine', conflict, true]);
  }
});

test('元の中身に戻したら、直していないことになる', async () => {
  const { documents, drafts, view, ready } = await open({ a: 'one' });
  const file = await ready('a');
  const screen = view(file);
  screen.edit('one!');
  await file.settle();
  screen.edit('one');
  assert.deepEqual(await documents.unsaved(1, []), []);
  assert.deepEqual([file.dirty, drafts], [false, {}]);
});

test('保存している間に打ったものは、保存していない直しとして残る', async () => {
  const { texts, view, ready } = await open({ a: 'one' });
  const file = await ready('a');
  const screen = view(file);
  screen.edit('first');
  const saving = file.save();
  await Promise.resolve();
  screen.edit('first and more');
  await saving;
  await file.settle();
  assert.equal(file.dirty, texts.a !== 'first and more');
  await file.save();
  assert.deepEqual([texts.a, file.dirty], ['first and more', false]);
});

test('自動で保存するのは、設定したときだけで、ぶつかっていれば待つ', async () => {
  const { texts, view, ready } = await open({ a: 'one' }, { autosave: true, autosave_delay: 30 });
  const file = await ready('a');
  const screen = view(file);
  screen.edit('two');
  assert.equal(texts.a, 'one');
  await pause(80);
  assert.deepEqual([texts.a, file.dirty], ['two', false]);
  screen.edit('three');
  texts.a = 'agent';
  await pause(80);
  assert.deepEqual([texts.a, file.conflict], ['agent', 'changed']);
  const manual = await open({ a: 'one' }, { autosave: false, autosave_delay: 1 });
  view(await manual.ready('a')).edit('x');
  await pause(50);
  assert.equal(manual.texts.a, 'one');
});

test('閉じる前の「保存」と「保存しない」は、まだ画面に出していないタブのものにも効く', async () => {
  const { documents, texts, drafts } = await open({ a: 'one', b: 'two', c: 'three' });
  for (const path of ['a', 'b', 'c']) drafts[path] = { path, text: `${path} mine`, format: FORMAT, version: `v:${texts[path]}` };
  texts.b = 'agent';
  assert.equal(await documents.saveAll(1, ['a', 'b']), false, '外で変わったものは、保存できない');
  assert.deepEqual([texts.a, texts.b], ['a mine', 'agent']);
  await documents.discardAll(1, ['c']);
  assert.deepEqual([texts.c, drafts.c], ['three', undefined]);
  documents.prune(1, ['b']);
  assert.ok(documents.open(1, 'b').conflict && !documents.open(1, 'a').document, '見せていないものだけを忘れる');
});
