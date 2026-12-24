import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';
import type { Config, CustomTheme } from './config.ts';
import type { Plugin } from './plugin.ts';
import { COLORS, themeCss, themesFor } from './theme.ts';

const read = (path: string) => readFileSync(new URL(path, import.meta.url), 'utf8');
/** core が受け取る色の名前 */
const names = [.../const COLORS[^=]*= &\[(.*?)\];/s.exec(read('../../../crates/kernel/src/theme.rs'))![1].matchAll(/"(\w+)"/g)].map(([, name]) => name);
const all = Object.fromEntries(names.map((name) => [name, '#123456']));
const plugin = (base: 'light' | 'dark') => ({ id: 'x', themes: [{ id: 'one', title: 'One', base, colors: all }] }) as unknown as Plugin;
const own = (colors: Record<string, string>): Record<string, CustomTheme> => ({ mine: { title: 'Mine', base: 'dark', colors } });
const css = (light_theme: string, dark_theme: string, themes: Config['themes'], plugins: Plugin[]) => themeCss({ appearance: { light_theme, dark_theme } as Config['appearance'], themes }, plugins);

test('core が受け取る色は、どれも、画面かターミナルの色になり、編集の画面に並ぶ', () => {
  const used = [...css('', 'x.one', {}, [plugin('dark')]).matchAll(/(--[\w-]+): #123456;/g)].map(([, variable]) => variable);
  assert.equal(new Set(used).size, names.length);
  const known = [...read('../app.css').matchAll(/^ {2}(--[\w-]+):/gm)].map(([, variable]) => variable);
  assert.deepEqual(used.filter((variable) => !known.includes(variable)), []);
  assert.deepEqual(COLORS.toSorted(), names.toSorted());
  const fields = [...read('../features/settings/ThemeEditor.svelte').matchAll(/^ {4}\['(\w+)', t\(/gm)].map(([, name]) => name);
  assert.deepEqual(fields.toSorted(), names.toSorted());
});

test('枠の色は、書いていなければ強調の色になる', () => {
  const chosen = (colors: Record<string, string>) => css('', 'mine', own(colors), []);
  assert.match(chosen({ accent: '#111111' }), /--focus: #111111;/);
  assert.match(chosen({ accent: '#111111', focus: '#222222' }), /--focus: #222222;/);
  assert.doesNotMatch(chosen({ panel: '#111111' }), /--focus/);
});

test('明るさの合うものだけを選べ、選んでいなければ何も変えない', () => {
  assert.deepEqual(themesFor('light', own(all), [plugin('dark')]), []);
  assert.deepEqual(themesFor('dark', own(all), [plugin('dark')]).map(({ id, title }) => [id, title]), [['x.one', 'One'], ['mine', 'Mine']]);
  for (const chosen of ['', 'x.two', 'x.one', 'mine']) {
    assert.doesNotMatch(css(chosen, '', own(all), [plugin('dark')]), /#123456/);
  }
});
