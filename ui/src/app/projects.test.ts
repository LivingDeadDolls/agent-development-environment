import assert from 'node:assert/strict';
import { after, test } from 'node:test';
import { fileURLToPath } from 'node:url';
import { createServer } from 'vite';

// ほかの試験と同時に動くので、キャッシュを分ける
const vite = await createServer({ root: fileURLToPath(new URL('../..', import.meta.url)), cacheDir: 'node_modules/.vite-projects-test', server: { middlewareMode: true, ws: false }, appType: 'custom', logLevel: 'error' });
after(() => vite.close());

/** 足したものが並ぶ一覧と、それを使う、プロジェクトの足し方。 */
async function start(port: object) {
  const { Workspace } = await vite.ssrLoadModule('/src/app/workspace.svelte.ts');
  const { Projects } = await vite.ssrLoadModule('/src/app/projects.svelte.ts');
  const board = { opened: null, projects: [] as { id: number; name: string; path: string }[], tasks: [] };
  const workspace = new Workspace({ board: async () => ({ ...board }), openTask: async () => {} });
  const add = async (path: string) => {
    if (path.endsWith('.txt')) throw { key: 'error-folder-missing' };
    const project = { id: board.projects.length + 1, name: path, path };
    board.projects = [...board.projects, project];
    return project;
  };
  return { workspace, projects: new Projects({ add, inside: async () => [], ...port }, workspace), add };
}
const settle = () => new Promise((done) => setTimeout(done));

test('選んだフォルダを足し、続けてタスクを作る。中にリポジトリがあれば、どう足すかを聞く', async () => {
  let picked: string | null = '/a';
  const { workspace, projects } = await start({ choose: async () => picked, inside: async (folder: string) => (folder === '/many' ? ['/many/x', '/many/y'] : []) });
  await projects.choose();
  assert.deepEqual([workspace.creating?.path, workspace.added, workspace.board.projects.length], ['/a', { project: 1 }, 1]);
  workspace.creating = null;
  projects.guiding = true;
  await projects.choose();
  assert.deepEqual([workspace.creating, workspace.added], [null, { project: 2 }], '案内の中では、案内のボタンで進む');
  projects.guiding = false;
  picked = null;
  await projects.choose();
  assert.equal(workspace.creating, null, '選ばずに閉じた');
  picked = '/many';
  await projects.choose();
  assert.deepEqual(projects.asking, { kind: 'inside', folder: '/many', inside: ['/many/x', '/many/y'] });
  await projects.add(['/many/x', '/many/y']);
  assert.deepEqual([workspace.creating, workspace.board.projects.length], [null, 4], 'いくつも足したら、タスクは作り始めない');
  // 途中に足せないものがあれば、知らせる。先に足せたものは残る
  await projects.drop(['/b', '/note.txt']);
  assert.deepEqual([workspace.error?.key, workspace.board.projects.length, workspace.added], ['error-folder-missing', 5, { project: 5 }]);
});

test('クローンは裏で進み、終わると一覧に入る。失敗したらやり直せ、やめると消える', async () => {
  const running = new Map<number, { done: () => void; fail: (key: string) => void; tell: (percent: number) => void }>();
  const { workspace, projects, add } = await start({
    target: async (url: string, place: string, name: string) => {
      if (!url) throw { key: 'error-clone-address' };
      return `${place}/${name}`;
    },
    clone: (id: number, _: string, folder: string, tell: (percent: number) => void) =>
      new Promise((done, fail) => running.set(id, { tell, done: () => done(add(folder)), fail: (key) => fail({ key }) })),
    cancel: async (id: number) => running.get(id)!.fail('error-clone-stopped'),
  });
  // 画面が無い所で動かすので、開いているダイアログも無い
  globalThis.document ??= { querySelector: () => null } as unknown as Document;
  await assert.rejects(projects.clone('', '/w', 'a'), { key: 'error-clone-address' });
  assert.deepEqual(projects.clones, []);
  const secret = 'https://me:token@example.com/a';
  await projects.clone(secret, '/w', 'a');
  await projects.clone(secret, '/w', 'b');
  running.get(1)!.tell(40);
  assert.deepEqual(projects.clones, [{ id: 1, name: 'a', percent: 40, error: null }, { id: 2, name: 'b', percent: 0, error: null }]);
  projects.cancel(2);
  running.get(1)!.fail('error-clone-refused');
  await settle();
  assert.deepEqual(projects.clones, [{ id: 1, name: 'a', percent: 40, error: { key: 'error-clone-refused' } }], 'やめたものは消え、失敗したものは残る');
  assert.ok(!JSON.stringify(projects.clones).includes('token'));
  projects.retry(1);
  assert.deepEqual(projects.clones, [{ id: 1, name: 'a', percent: 0, error: null }]);
  running.get(1)!.done();
  await settle();
  assert.deepEqual([projects.clones, workspace.board.projects[0].path, workspace.creating?.path], [[], '/w/a', '/w/a']);
  await projects.clone(secret, '/w', 'c');
  running.get(1)!.fail('error-clone-refused');
  await settle();
  projects.cancel(1);
  assert.deepEqual(projects.clones, [], '止まったものは、閉じるだけ');
});
