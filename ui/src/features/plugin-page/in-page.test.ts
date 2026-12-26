import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';
import { runInNewContext } from 'node:vm';

const script = readFileSync(new URL('../../../../apps/desktop/src/in-page.js', import.meta.url), 'utf8');

/** プラグインのページに、本体から言語が届くところを試す。 */
function page(lang: string) {
  const root = { lang };
  const parent = { postMessage() {} };
  const listeners = new Map<string, (event: object) => void>();
  runInNewContext(script, {
    parent,
    top: parent,
    window: {},
    document: { documentElement: root, hasFocus: () => false },
    CSSStyleSheet: class {},
    addEventListener: (name: string, listener: (event: object) => void) => listeners.set(name, listener),
  });
  const send = (lang: string) => listeners.get('message')!({ source: parent, data: { lang }, stopImmediatePropagation() {} });
  return { root, send };
}

test('プラグインのページは本体の言語を引き継ぎ、ページで決めた言語は上書きしない', () => {
  const { root, send } = page('');
  send('ja');
  assert.equal(root.lang, 'ja');
  send('en');
  assert.equal(root.lang, 'en');
  root.lang = 'fr';
  send('ja');
  assert.equal(root.lang, 'fr');

  const own = page('ja');
  own.send('ja');
  own.send('en');
  assert.equal(own.root.lang, 'ja');
});
