import assert from 'node:assert/strict';
import { test } from 'node:test';
import type { AppContext } from '../../app/context.ts';
import { otherwise } from './otherwise.ts';

test('打ったものは、その名前のタスクになるか、ブラウザーで開く。URL なら、開くほうが先', async () => {
  const done: unknown[] = [];
  const app = {
    format: (key: string) => key,
    workspace: { task: 2 as number | null, board: { projects: [{ id: 1 }] as object[] }, toTerminal: () => done.push('terminal') },
    pages: { port: { open: async (...asked: unknown[]) => (done.push(asked), '2.5') } },
    host: { showTab: async (tab: string) => void done.push(tab) },
  };
  const rows = (text: string) => otherwise(app as unknown as AppContext, text, (title) => done.push(title));
  const ids = (text: string) => rows(text).map(({ id }) => id);
  for (const text of ['ログインを直す', 'https', 'local', 'a:3000']) assert.deepEqual(ids(text), ['task', 'page'], text);
  for (const text of ['https://a.example', 'HTTP://a', 'localhost:3000', 'localhost', ':5173/app']) assert.deepEqual(ids(text), ['page', 'task'], text);
  for (const row of rows('a')) await row.run!();
  assert.deepEqual(done, ['a', 'terminal', [2, 'a'], '2.5']);
  app.workspace.task = null;
  assert.deepEqual(ids(':1'), ['task']);
  app.workspace.board.projects = [];
  assert.deepEqual(ids(':1'), []);
});
