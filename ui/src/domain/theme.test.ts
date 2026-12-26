import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';
import type { Config, CustomTheme } from './config.ts';
import type { Plugin } from './plugin.ts';
import { STANDARD } from './standard-themes.ts';
import { ANSI, pageCss, standardColors, themeCss, themesFor } from './theme.ts';

const read = (path: string) => readFileSync(new URL(path, import.meta.url), 'utf8');
/** core が受け取る色の名前 */
const names = [.../const COLORS[^=]*= &\[(.*?)\];/s.exec(read('../../../crates/kernel/src/theme.rs'))![1].matchAll(/"(\w+)"/g)].map(([, name]) => name);
const all = Object.fromEntries(names.map((name) => [name, '#123456']));
const plugin = (base: 'light' | 'dark') => ({ id: 'x', themes: [{ id: 'one', title: 'One', base, colors: all }] }) as unknown as Plugin;
const own = (colors: Record<string, string>): Record<string, CustomTheme> => ({ mine: { title: 'Mine', base: 'dark', colors } });
const css = (light_theme: string, dark_theme: string, themes: Config['themes'], plugins: Plugin[], theme: 'system' | 'light' | 'dark' = light_theme ? 'light' : 'dark') => themeCss({ appearance: { theme, light_theme, dark_theme } as Config['appearance'], themes }, plugins);

test('core が受け取る色は、どれも、画面かターミナルの色になり、編集の画面に並ぶ', () => {
  const used = [...css('', 'x.one', {}, [plugin('dark')]).matchAll(/(--[\w-]+): #123456;/g)].map(([, variable]) => variable);
  assert.equal(new Set(used).size, names.length);
  const known = [...ANSI.map((name) => `--ansi-${name}`), ...[...read('../app.css').matchAll(/^ {2}(--[\w-]+):/gm)].map(([, variable]) => variable)];
  assert.deepEqual(used.filter((variable) => !known.includes(variable)), []);
  const fields = [...read('../features/settings/ThemeEditor.svelte').matchAll(/^ {4}\['(\w+)', t\(/gm)].map(([, name]) => name);
  assert.deepEqual(fields.toSorted(), names.toSorted());
});

test('編集の画面に出す標準の値が、app.css と xterm.js の値と同じ', () => {
  const [light, dark] = (['light', 'dark'] as const).map(standardColors);
  assert.deepEqual(Object.keys(dark).toSorted(), names.toSorted());
  const xterm = [...read('../../node_modules/@xterm/xterm/src/browser/Types.ts').matchAll(/css\.toColor\('(#\w+)'\)/g)].map(([, color]) => color);
  assert.deepEqual([light, dark].map((colors) => Object.values(colors).slice(-16)), [xterm, xterm]);
  // 色ごとに目印の値を付けた配色から、どの変数になるかを見る
  const numbered = Object.fromEntries(names.map((name, i) => [name, `#${String(i).padStart(6, '0')}`]));
  for (const [, variable, mark] of css('', 'mine', own(numbered), []).matchAll(/(--(?!ansi)[\w-]+): (#\d+);/g)) {
    const name = names[Number(mark.slice(1))];
    const value = light[name] === dark[name] ? light[name] : `light-dark(${light[name]}, ${dark[name]})`;
    assert.ok(read('../app.css').includes(`\n  ${variable}: ${value};\n`), `${variable}: ${value}`);
  }
});

test('ページに渡す色は、画面の色の全部で、選んだ配色が後に来る', () => {
  const text = pageCss({ appearance: { theme: 'dark', light_theme: '', dark_theme: 'mine' } as Config['appearance'], themes: own({ panel: '#111111' }) }, []);
  for (const [, variable] of css('x.one', '', {}, [plugin('light')]).matchAll(/(--(?!ansi)[\w-]+):/g)) assert.ok(text.includes(`${variable}: light-dark(`), variable);
  assert.ok(text.indexOf('--panel: #111111') > text.indexOf('--panel: light-dark('));
});

test('枠の色は、書いていなければ強調の色になる', () => {
  const chosen = (colors: Record<string, string>) => css('', 'mine', own(colors), []);
  assert.match(chosen({ accent: '#111111' }), /--focus: #111111;/);
  assert.match(chosen({ accent: '#111111', focus: '#222222' }), /--focus: #222222;/);
  assert.doesNotMatch(chosen({ panel: '#111111' }), /--focus/);
});

test('明るさの合うものだけを選べ、選んでいなければ何も変えない', () => {
  assert.deepEqual(themesFor('light', own(all), [plugin('dark')]).map(({ id }) => id), ['colors.cream']);
  assert.deepEqual(themesFor('dark', own(all), [plugin('dark')]).map(({ id, title }) => [id, title]), [['colors.blue-gray', 'theme-blue-gray'], ['x.one', 'One'], ['mine', 'Mine']]);
  for (const chosen of ['', 'x.two', 'x.one', 'mine']) {
    assert.doesNotMatch(css(chosen, '', own(all), [plugin('dark')]), /#123456/);
  }
  // 「システム」なら、前に選んだものが残っていても、標準のまま
  assert.equal(css('', 'mine', own(all), [], 'system'), '');
});

test('標準のテーマは、Rust の側の表と同じで、決まった名前の色だけを使う', () => {
  const rust = readFileSync(new URL('../../../crates/kernel/src/theme.rs', import.meta.url), 'utf8');
  const listed = [.../const STANDARD[^;]*;/.exec(rust)![0].matchAll(/\("([^"]+)", Base::(\w+)\)/g)].map(([, id, base]) => [id, base.toLowerCase()]);
  assert.deepEqual(STANDARD.map(({ id, base }) => [id, base]), listed);
  const names = Object.keys(standardColors('dark'));
  for (const { id, colors } of STANDARD) for (const [name, color] of Object.entries(colors)) assert.ok(names.includes(name) && /^#[0-9a-f]{6}$/.test(color), `${id} ${name}`);
});
