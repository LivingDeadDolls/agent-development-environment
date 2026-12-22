import assert from 'node:assert/strict';
import { after, test } from 'node:test';
import { fileURLToPath } from 'node:url';
import { createServer } from 'vite';

const vite = await createServer({
  root: fileURLToPath(new URL('../..', import.meta.url)),
  server: { middlewareMode: true, ws: false },
  appType: 'custom',
  logLevel: 'error',
});
after(() => vite.close());

/** 文言の表から来た文に付ける印。印の無い文字が画面に残っていたら、直書きか、文言を通していない値。 */
const mark = (key: string) => `⟦${key}⟧`;
const ATTRIBUTES = /\s(?:title|aria-label|aria-description|placeholder|alt)="([^"]*)"/g;
const BUTTONS = /<input\b(?=[^>]*\stype="(?:submit|button|reset)")[^>]*\svalue="([^"]*)"/g;

function untranslated(html: string): string[] {
  const attributes = [...html.matchAll(ATTRIBUTES), ...html.matchAll(BUTTONS)].map((m) => m[1]);
  const texts = html.replace(/<!--.*?-->/gs, '').split(/<[^>]*>/);
  // 描画すると記号は &lt; や &amp; になる
  return [...texts, ...attributes].map((s) => s.replace(/⟦[^⟧]*⟧|&#?\w+;/g, '').trim()).filter((s) => /\p{L}/u.test(s));
}

test('画面の文字がすべて文言の表から来ている', async () => {
  const { render } = await vite.ssrLoadModule('svelte/server');
  const { default: App } = await vite.ssrLoadModule('/src/App.svelte');
  const { head, body } = await render(App, { props: { t: mark } });
  assert.match(body, /⟦home-empty⟧/);
  assert.deepEqual(untranslated(head + body), []);
});

test('印の無い文字と属性を見つける', () => {
  assert.deepEqual(untranslated('<!--x--><p title="Tip">⟦a⟧ Hello</p><i alt="⟦b⟧">&lt; 1 &amp;</i><input value="Send" type="submit"><input type="radio" value="a">'), ['Hello', 'Tip', 'Send']);
});
