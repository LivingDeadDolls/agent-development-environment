import assert from 'node:assert/strict';
import { after, test } from 'node:test';
import { fileURLToPath } from 'node:url';
import { createServer } from 'vite';
import { FIRST_VIEW, type Board, type Task, type TaskChange } from '../domain/workspace.ts';

// ほかのテストと同時に動くので、キャッシュを分ける
const vite = await createServer({ root: fileURLToPath(new URL('../..', import.meta.url)), cacheDir: 'node_modules/.vite-tidy-test', server: { middlewareMode: true, ws: false }, appType: 'custom', logLevel: 'error' });
after(() => vite.close());

/** core のふり。タスクは 1〜5 で、どれも同じプロジェクトのもの */
async function start(more: Record<number, Partial<Task>> = {}) {
  const { Workspace } = await vite.ssrLoadModule('/src/app/workspace.svelte.ts');
  let tasks: Task[] = [1, 2, 3, 4, 5].map((id) => ({ id, project: 9, title: `${id}`, folder: null, pinned: false, archived: null, snoozed: null, unread: false, muted: false, state: '', note: '', active: 0, parent: null, by_cli: false, auto: false, ...more[id] }));
  const board = (): Board => ({ projects: [{ id: 9, name: 'p', path: '/p', folder_name: 'p', icon: null, group: '' }], tasks, opened: 2 });
  const asked: [number[], TaskChange][] = [];
  const workspace = new Workspace({
    board: async () => board(),
    view: async () => ({ width: 300 }),
    saveView: async () => {},
    openTask: async () => {},
    changeTasks: async (ids: number[], change: TaskChange) => {
      asked.push([ids, change]);
      tasks = tasks.map((task) => (ids.includes(task.id) ? { ...task, ...change } : task));
      return board();
    },
    moveTasks: async (ids: number[], before: number | null) => {
      const [moving, rest] = [tasks.filter(({ id }) => ids.includes(id)), tasks.filter(({ id }) => !ids.includes(id))];
      const at = before === null ? rest.length : rest.findIndex(({ id }) => id === before);
      tasks = rest.toSpliced(at, 0, ...moving);
      return board();
    },
  });
  await workspace.load();
  return { workspace, tidy: workspace.tidy, asked, ids: () => workspace.board.tasks.map(({ id }: Task) => id), first: tasks };
}

test('片付けると次のタスクを開き、続けて片付けたものは、まとめて元に戻る', async () => {
  const { workspace, tidy, first } = await start();
  await tidy.archive([2], 3);
  assert.equal(workspace.task, 3);
  await tidy.archive([3], 4);
  await tidy.archive([5], null);
  assert.equal(workspace.task, 4, '開いていないものを片付けても、移らない');
  assert.deepEqual([tidy.last.act, tidy.last.tasks.map(({ id }: Task) => id)], ['archive', [2, 3, 5]]);
  await tidy.undo();
  assert.deepEqual([workspace.board.tasks, workspace.task, tidy.last], [first, 2, null]);
  // 次が無ければ、プロジェクトを選んだまま閉じる。その後で別のものを開いていたら、戻しても移らない
  await tidy.archive([2], null);
  assert.deepEqual([workspace.task, workspace.project], [null, 9]);
  workspace.task = 5;
  await tidy.undo();
  assert.equal(workspace.task, 5);
});

test('前の値がそれぞれ違っても、元に戻る。変わらないものは、数えない', async () => {
  const { workspace, tidy, asked, first } = await start({ 1: { archived: 7 }, 3: { archived: 8 }, 4: { pinned: true } });
  await tidy.restore([1, 2, 3]);
  assert.deepEqual([asked, tidy.last.tasks.length], [[[[1, 3], { archived: null, snoozed: null }]], 2]);
  await tidy.undo();
  assert.deepEqual(workspace.board.tasks, first);
  await tidy.pin([4], true);
  assert.equal(tidy.last, null);
  await tidy.pin([1], true);
  await tidy.pin([4], false);
  assert.deepEqual([tidy.last.act, tidy.last.tasks.length], ['unpin', 1], '別の種類は、まとめない');
});

test('動かしたものは、いくつでも元の並びに戻る', async () => {
  const { tidy, ids, workspace, first } = await start({ 4: { pinned: true, archived: 3 } });
  await tidy.move([2, 3, 5], 1);
  assert.deepEqual(ids(), [2, 3, 5, 1, 4]);
  await tidy.move([1], null);
  assert.deepEqual(ids(), [2, 3, 5, 4, 1]);
  await tidy.undo();
  assert.deepEqual(workspace.board.tasks, first);
  await tidy.move([2], 3);
  assert.equal(tidy.last, null, '元の場所に放した');
  // ほかの段に放した
  await tidy.place([first[3]], { pinned: false }, 1);
  assert.deepEqual([ids(), workspace.board.tasks[0], tidy.last.act], [[4, 1, 2, 3, 5], { ...first[3], pinned: false, archived: null }, 'restore']);
  await tidy.undo();
  assert.deepEqual(workspace.board.tasks, first);
  // いくつかを一緒に。動かすものの前に放したら、その次のものの前に入る
  await tidy.place([first[1], first[2]], { pinned: true }, 3);
  assert.deepEqual([ids(), tidy.last.act, tidy.last.tasks.length], [[1, 2, 3, 4, 5], 'pin', 2]);
  await tidy.undo();
  assert.deepEqual(workspace.board.tasks, first);
});

test('スヌーズも、開いていたら次へ移り、状態と一緒に、別々に元に戻る', async () => {
  const { workspace, tidy, first } = await start({ 3: { state: 'todo' } });
  await tidy.state([2, 3], 'done');
  await tidy.undo();
  assert.deepEqual(workspace.board.tasks, first, '前の状態は、それぞれ違う');
  await tidy.snooze([2], 9, 3);
  assert.deepEqual([workspace.task, workspace.board.tasks[1].snoozed], [3, 9]);
  await tidy.undo();
  assert.deepEqual([workspace.task, workspace.board.tasks], [2, first]);
});

test('サイドバーの見せ方は、覚えてあるものに、無い項目を足して使う', async () => {
  const { workspace } = await start();
  assert.deepEqual(workspace.view.now, { ...FIRST_VIEW, width: 300 });
});
