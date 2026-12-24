import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';
import type { Plugin } from './plugin.ts';
import { ANSI, themeCss, themesFor } from './theme.ts';

const read = (path: string) => readFileSync(new URL(path, import.meta.url), 'utf8');
/** core が受け取る色の名前 */
const names = [.../const COLORS[^=]*= &\[(.*?)\];/s.exec(read('../../../crates/plugin/src/lib.rs'))![1].matchAll(/"(\w+)"/g)].map(([, name]) => name);
const plugin = (base: 'light' | 'dark') => ({ id: 'x', themes: [{ id: 'one', title: 'One', base, colors: Object.fromEntries(names.map((name) => [name, '#123456'])) }] }) as unknown as Plugin;

test('core が受け取る色は、どれも、画面かターミナルの色になる', () => {
  const css = themeCss({ light_theme: '', dark_theme: 'x.one' }, [plugin('dark')]);
  const used = [...css.matchAll(/(--[\w-]+): #123456;/g)].map(([, variable]) => variable);
  assert.equal(new Set(used).size, names.length);
  const known = [...ANSI.map((name) => `--ansi-${name}`), ...[...read('../app.css').matchAll(/^ {2}(--[\w-]+):/gm)].map(([, variable]) => variable)];
  assert.deepEqual(used.filter((variable) => !known.includes(variable)), []);
});

test('枠の色は、書いていなければ強調の色になる', () => {
  const css = (colors: Record<string, string>) => themeCss({ light_theme: '', dark_theme: 'x.one' }, [{ id: 'x', themes: [{ id: 'one', title: '', base: 'dark', colors }] } as unknown as Plugin]);
  assert.match(css({ accent: '#111111' }), /--focus: #111111;/);
  assert.match(css({ accent: '#111111', focus: '#222222' }), /--focus: #222222;/);
  assert.doesNotMatch(css({ panel: '#111111' }), /--focus/);
});

test('明るさの合うものだけを選べ、選んでいなければ何も変えない', () => {
  assert.deepEqual(themesFor('light', [plugin('dark')]), []);
  for (const chosen of ['', 'x.two', 'x.one']) {
    assert.doesNotMatch(themeCss({ light_theme: chosen, dark_theme: '' }, [plugin('dark')]), /#123456/);
  }
});
