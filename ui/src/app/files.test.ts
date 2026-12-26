import assert from 'node:assert/strict';
import { after, test } from 'node:test';
import { fileURLToPath } from 'node:url';
import { createServer } from 'vite';

// ほかの試験と同時に動くので、キャッシュを分ける
const vite = await createServer({ root: fileURLToPath(new URL('../..', import.meta.url)), cacheDir: 'node_modules/.vite-files-test', server: { middlewareMode: true, ws: false }, appType: 'custom', logLevel: 'error' });
after(() => vite.close());

/** フォルダ → 名前の一覧で作る、偽のディスク。末尾が / ならフォルダ、- なら git が無視している。 */
function disk(folders: Record<string, string[]>) {
  const asked: string[][] = [];
  const entry = (folder: string, text: string) => {
    const name = text.replace(/[/-]+$/, '');
    return { path: folder ? `${folder}/${name}` : name, name, folder: text.includes('/', name.length), link: false, ignored: text.endsWith('-') };
  };
  const port = {
    list: async (_: number, all: string[]) => {
      asked.push(all);
      return all.map((folder) => (folders[folder] ? { entries: folders[folder].map((text) => entry(folder, text)), more: 0 } : null));
    },
    marks: async () => ({}),
  };
  return { port, asked, folders };
}
/** 設定の `[files]` */
const everything = () => ({ hidden: true, ignored: true });
const shown = (tree: { rows: { path: string; open: boolean }[] }) => tree.rows.map(({ path, open }) => (open ? `${path} 開` : path));
/** 頼んだことが、全部終わるまで待つ */
const settled = () => new Promise((done) => setTimeout(done, 20));

test('開いたフォルダの中だけを読み、外で変わった所だけを読み直す', async () => {
  const { FileTree } = await vite.ssrLoadModule('/src/app/files.svelte.ts');
  const { port, asked, folders } = disk({ '': ['src/', 'target/-', 'b10', 'b9'], src: ['a.rs', 'deep/'], 'src/deep': ['x'], target: ['debug/'] });
  const tree = new FileTree(1, port, everything);
  await tree.load();
  assert.deepEqual(shown(tree), ['src', 'target', 'b9', 'b10']);
  await tree.toggle(tree.rows[0]);
  assert.deepEqual(shown(tree), ['src 開', 'src/deep', 'src/a.rs', 'target', 'b9', 'b10']);
  assert.deepEqual(asked, [[''], ['src']]);

  asked.length = 0;
  folders.src.push('new.rs');
  tree.changed(['src/new.rs', '.git']);
  await settled();
  assert.deepEqual([asked, shown(tree).includes('src/new.rs')], [[['src']], true]);

  // 無視しているものの中と、git の状態だけなら、木は読み直さない
  asked.length = 0;
  tree.changed(['target/debug/x', '.git']);
  await settled();
  assert.deepEqual(asked, []);

  // 開いていたフォルダが消えて、また作られた
  delete folders.src;
  folders[''] = ['b9'];
  tree.changed(null);
  await settled();
  assert.deepEqual(shown(tree), ['b9']);
  await tree.toggle({ path: 'gone', name: 'gone', open: false });
  assert.deepEqual(shown(tree), ['b9'], '押す間に消えたフォルダ');
});

test('Object のプロパティと同じ名前のフォルダも、開くまでは未読。変更の通知と印も、普通の名前と同じ', async () => {
  const { FileTree } = await vite.ssrLoadModule('/src/app/files.svelte.ts');
  for (const name of ['constructor', 'toString', '__proto__']) {
    const { port, asked } = disk({ '': [`${name}/`], [name]: ['a'] });
    const tree = new FileTree(1, { ...port, marks: async () => ({ [`${name}/a`]: 'added' }) }, everything);
    await tree.load();
    assert.equal(tree.rows[0].mark, null, name);
    tree.changed([`${name}/sub/a`]);
    await tree.toggle(tree.rows[0]);
    assert.deepEqual([asked, shown(tree)], [[[''], [''], [name]], [`${name} 開`, `${name}/a`]], name);
    assert.equal(tree.rows[1].mark, 'added');
    await tree.toggle(tree.rows[0]);
    await tree.toggle(tree.rows[0]);
    assert.deepEqual(asked.at(-1), [name]);
    assert.equal(tree.error, null);
  }
});

test('まとめて届いた変更で、読み直すフォルダと git に聞くかどうかを決める', async (t) => {
  const { FileTree } = await vite.ssrLoadModule('/src/app/files.svelte.ts');
  const { port, asked, folders } = disk({ '': ['src/', 'target/debug/-'], src: ['deep/', 'out/-'], 'src/deep': ['a'] });
  const marks = t.mock.method(port, 'marks');
  const tree = new FileTree(1, port, everything);
  t.mock.timers.enable({ apis: ['setTimeout'] });
  await tree.load();
  await tree.toggle(tree.rows[0]);
  await tree.toggle(tree.rows[1]);
  const check = async (paths: string[] | null, reads: string[][], git: number) => {
    asked.length = 0;
    marks.mock.resetCalls();
    tree.changed(paths);
    t.mock.timers.runAll(); // git に聞き直せるようになるまで進める
    await new Promise((done) => setImmediate(done));
    assert.deepEqual([asked, marks.mock.callCount()], [reads, git], JSON.stringify(paths));
  };

  const ignored = ['src/out/a', 'src/out/sub/b', 'target/debug/a', 'target/debug/b'];
  await check(ignored, [], 0);
  await check(['.git', ...ignored], [], 1);
  // src はすでに読み直す予定でも、入れ替わった下のフォルダを忘れない
  await check(['src/b', 'src/deep', ...ignored, 'target/debug2/x'], [['src', 'src/deep', '']], 1);
  await check(['target/debug/a', 'target/debug'], [['']], 1);

  // 無視の規則が変わったら、前の判定は使わない
  folders[''] = ['src/', 'target/debug/'];
  await check(null, [['', 'src', 'src/deep']], 1);
  await check(['target/debug/b'], [['']], 1);
});

test('1 行につながっていたフォルダは、分かれても、開いたままになる', async () => {
  const { FileTree } = await vite.ssrLoadModule('/src/app/files.svelte.ts');
  const { port, folders } = disk({ '': ['src/main/java/'], 'src/main/java': ['A.java'] });
  const tree = new FileTree(1, port, everything);
  await tree.load();
  await tree.toggle(tree.rows[0]);
  assert.deepEqual(shown(tree), ['src/main/java 開', 'src/main/java/A.java']);
  Object.assign(folders, { '': ['src/'], src: ['main/java/', 'b'], 'src/main': ['java/'] });
  tree.changed(['src/b']);
  await settled();
  assert.deepEqual(shown(tree), ['src 開', 'src/main/java 開', 'src/main/java/A.java', 'src/b']);
  await tree.toggle(tree.rows[1]);
  assert.deepEqual(shown(tree), ['src 開', 'src/main/java', 'src/b']);
});

test('つながった行を開いたまま読み直しても、その途中に足されたものが出る', async () => {
  const { FileTree } = await vite.ssrLoadModule('/src/app/files.svelte.ts');
  const { port, folders } = disk({ '': ['.github/workflows/'], '.github': ['workflows/'], '.github/workflows': ['ci.yml'] });
  const tree = new FileTree(1, port, everything);
  await tree.load();
  await tree.toggle(tree.rows[0]);
  // 別のタスクへ移って戻ると、全部を読み直す
  await tree.load();
  Object.assign(folders, { '': ['.github/'], '.github': ['workflows/', 'dependabot.yml'] });
  tree.changed(['.github/dependabot.yml']);
  await settled();
  assert.deepEqual(shown(tree), ['.github 開', '.github/workflows 開', '.github/workflows/ci.yml', '.github/dependabot.yml']);
  // フォルダごと入れ替わると、知らせは、そのフォルダの名前だけで届く
  folders['.github/workflows'] = ['release.yml'];
  tree.changed(['.github/workflows']);
  await settled();
  assert.deepEqual(shown(tree)[2], '.github/workflows/release.yml');
});

test('まとめて選べて、選んだフォルダの中のものは、操作の相手に入れない', async () => {
  const { FileTree } = await vite.ssrLoadModule('/src/app/files.svelte.ts');
  const { port } = disk({ '': ['src/', 'a', 'b', 'c'], src: ['x', 'y'] });
  const tree = new FileTree(1, port, everything);
  await tree.load();
  await tree.toggle(tree.rows[0]);
  const chosen = () => tree.chosen.map(({ path }: { path: string }) => path);
  tree.select('src/x');
  tree.select('b', 'range');
  assert.deepEqual([[...tree.selected], tree.current], [['src/x', 'src/y', 'a', 'b'], 'b']);
  // 起点は動かないので、逆の向きにも選び直せる
  tree.select('src', 'range');
  assert.deepEqual([...tree.selected], ['src', 'src/x']);
  assert.deepEqual(chosen(), ['src']);
  tree.select('c', 'toggle');
  tree.select('src', 'toggle');
  assert.deepEqual(chosen(), ['src/x', 'c']);
  tree.select('a');
  assert.deepEqual(chosen(), ['a']);
});

test('作ったものは、途中のフォルダを開いて見せる', async () => {
  const { FileTree } = await vite.ssrLoadModule('/src/app/files.svelte.ts');
  const { port, folders } = disk({ '': ['src/', 'a'], src: ['x'] });
  const tree = new FileTree(1, port, everything);
  await tree.load();
  Object.assign(folders, { src: ['x', 'new/'], 'src/new': ['deep/'], 'src/new/deep': ['b.ts'] });
  await tree.reveal(['src/new/deep/b.ts']);
  assert.deepEqual(shown(tree), ['src 開', 'src/new 開', 'src/new/deep 開', 'src/new/deep/b.ts', 'src/x', 'a']);
  assert.deepEqual([[...tree.selected], tree.current], [['src/new/deep/b.ts'], 'src/new/deep/b.ts']);
  await tree.collapse();
  assert.deepEqual(shown(tree), ['src', 'a']);
});

test('. で始まるものと、git が無視しているものは、設定で隠れる', async () => {
  const { FileTree } = await vite.ssrLoadModule('/src/app/files.svelte.ts');
  const { port } = disk({ '': ['.github/workflows/', '.env-', 'target/-', 'src/', 'a.b'], src: ['.x', 'y'] });
  const rows = async (hidden: boolean, ignored: boolean) => {
    const tree = new FileTree(1, port, () => ({ hidden, ignored }));
    await tree.load();
    await tree.reveal(['src/y']);
    return shown(tree);
  };
  assert.deepEqual(await rows(false, true), ['src 開', 'src/y', 'target', 'a.b']);
  assert.deepEqual(await rows(true, false), ['.github/workflows', 'src 開', 'src/.x', 'src/y', 'a.b']);
});

test('作業フォルダを読めなければ、理由を出し、戻ったら直る', async () => {
  const { FileTree } = await vite.ssrLoadModule('/src/app/files.svelte.ts');
  const { port } = disk({ '': ['a'] });
  let broken = true;
  const tree = new FileTree(1, { ...port, list: (...args: [number, string[]]) => (broken ? Promise.reject({ key: 'error-project-folder-missing' }) : port.list(...args)) }, everything);
  await tree.load();
  assert.deepEqual([tree.error.key, tree.rows, tree.empty], ['error-project-folder-missing', [], false]);
  broken = false;
  tree.changed(null);
  await settled();
  assert.deepEqual([tree.error, shown(tree)], [null, ['a']]);
});

test('見張るのは、受け取る側がある間だけで、タスクが替わったら相手も替える', async () => {
  const { Files } = await vite.ssrLoadModule('/src/app/files.svelte.ts');
  const log: string[] = [];
  let tell = (_: string[] | null) => {};
  const files = new Files({
    watch: (task: number, act: typeof tell) => {
      log.push(`+${task}`);
      tell = act;
      return () => void log.push(`-${task}`);
    },
  });
  const heard: string[] = [];
  const first = files.follow(1, () => heard.push('a'));
  const second = files.follow(1, () => heard.push('b'));
  tell(['x']);
  first();
  tell(['y']);
  assert.deepEqual([log, heard], [['+1'], ['a', 'b', 'b']]);
  // 新しい画面が受け取り始めてから、前の画面が外れることがある
  const third = files.follow(2, () => heard.push('c'));
  second();
  tell(['z']);
  assert.deepEqual([log, heard.at(-1)], [['+1', '-1', '+2'], 'c']);
  third();
  assert.deepEqual(log, ['+1', '-1', '+2', '-2']);
  assert.equal(files.tree(1), files.tree(1), '開いていたフォルダは残る');
});
