import assert from 'node:assert/strict';
import { test } from 'node:test';
import type { AppContext } from '../../app/context.ts';
import { fileItems } from './file-items.ts';

test('ファイルは、名前を集め終わる前でも見つかりしだい出し、行を指して開く', async () => {
  const done: unknown[] = [];
  const answers = [{ found: [], more: true }, { found: [{ text: 'src/日本\n語.ts', ignored: false, marks: [] }], more: true }, { found: [], more: false }, { found: [], more: true }];
  const app = {
    format: (key: string) => key,
    workspace: { task: 2 as number | null, toTerminal: () => done.push('terminal') },
    searches: {
      port: {
        names: async (...asked: unknown[]) => {
          done.push(asked);
          return answers.shift()!;
        },
        closeNames: () => done.push('close'),
      },
    },
    files: { port: { show: async (...asked: unknown[]) => void done.push(asked) } },
  };
  const source = fileItems(app as unknown as AppContext);
  const going = new AbortController().signal;
  const [one] = await source.find!('日本:12', going);
  assert.deepEqual([one.label, one.detail, done.splice(0)], ['日本␊語.ts', 'src', [[2, '日本', true], [2, '日本', false]]]);
  await one.run!();
  assert.deepEqual(done.splice(0), [[2, 'src/日本\n語.ts', { line: 12, column: 0 }, false], 'terminal']);
  assert.deepEqual(await source.find!('zz', going), []);
  // 続きを打ったら、待たない
  assert.deepEqual(await source.find!('z', AbortSignal.abort()), []);
  source.close!();
  answers.push({ found: [], more: false });
  await source.find!('a', going);
  assert.deepEqual(done.splice(0), [[2, 'zz', false], [2, 'z', false], 'close', [2, 'a', true]], '開き直すと、集め直す');
  for (const [task, query] of [[2, ':12'], [null, 'a']] as const) {
    app.workspace.task = task;
    assert.deepEqual([await source.find!(query, going), done.length], [[], 0], '名前が無いか、タスクを開いていない');
  }
});
