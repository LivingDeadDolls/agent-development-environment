import assert from 'node:assert/strict';
import { after, test } from 'node:test';
import { fileURLToPath } from 'node:url';
import { createServer } from 'vite';

const vite = await createServer({
  root: fileURLToPath(new URL('../..', import.meta.url)),
  server: { middlewareMode: true, ws: false },
  appType: 'custom',
  logLevel: 'error',
  // Node に任せると CommonJS 版が読まれ、名前付きの import が失敗する
  ssr: { noExternal: [/^@xterm\//] },
});
after(() => vite.close());

/** 文言の表から来た文に付ける印。印の無い文字が画面に残っていたら、直書きか、文言を通していない値。 */
const mark = (key: string) => `⟦${key}⟧`;
const ATTRIBUTES = /\s(?:title|aria-label|aria-description|placeholder|alt)="([^"]*)"/g;

function untranslated(html: string): string[] {
  const attributes = [...html.matchAll(ATTRIBUTES)].map((m) => m[1]);
  const texts = html.replace(/<!--.*?-->/gs, '').split(/<[^>]*>/);
  // 描画すると記号は &lt; や &amp; になる
  return [...texts, ...attributes].map((s) => s.replace(/⟦[^⟧]*⟧|&#?\w+;/g, '').trim()).filter((s) => /\p{L}/u.test(s));
}

test('画面の文字がすべて文言の表から来ている', async () => {
  const { render } = await vite.ssrLoadModule('svelte/server');
  const { default: App } = await vite.ssrLoadModule('/src/App.svelte');
  const { Workspace } = await vite.ssrLoadModule('/src/app/workspace.svelte.ts');
  const draw = async (state: object) => {
    const { head, body } = await render(App, { props: { format: mark, workspace: Object.assign(new Workspace({}), state), terminals: {} } });
    assert.deepEqual(untranslated(head + body), []);
    return body;
  };
  // 名前は利用者のデータなので、文字ではなく数字にして見分ける
  const board = { projects: [{ id: 1, name: '1', path: '/1' }], tasks: [{ id: 2, project: 1, title: '2' }] };
  assert.match(await draw({}), /⟦sidebar-empty⟧.*⟦terminal-none⟧/s);
  assert.match(await draw({ board, task: 2, error: { key: 'error-task-unknown' } }), /⟦task-add⟧.*⟦error-task-unknown⟧/s);
});

test('印の無い文字と属性を見つける', () => {
  assert.deepEqual(untranslated('<!--x--><p title="Tip">⟦a⟧ Hello</p><i alt="⟦b⟧">&lt; 1 &amp;</i>'), ['Hello', 'Tip']);
});
