import type { Config, CustomTheme } from './config.ts';
import type { Plugin } from './plugin.ts';
import { STANDARD } from './standard-themes.ts';

/** 画面の色。配色の色の名前（crates/kernel/src/theme.rs の COLORS）→ app.css の変数と、その値（ライト、ダーク） */
const SCREEN: Record<string, [variable: string, light: string, dark: string]> = {
  background: ['--bg', '#f6f7f9', '#0f1216'],
  panel: ['--panel', '#ffffff', '#151a20'],
  raised: ['--raised', '#eef1f4', '#1c232b'],
  text: ['--fg', '#1b2026', '#e6edf3'],
  muted: ['--muted', '#5d6874', '#8b98a5'],
  line: ['--line', '#d8dee5', '#26303a'],
  accent: ['--accent', '#5eead4', '#5eead4'],
  on_accent: ['--on-accent', '#0f1216', '#0f1216'],
  focus: ['--focus', '#0f766e', '#5eead4'],
  error: ['--err', '#b91c1c', '#f87171'],
  blocked: ['--warn', '#b45309', '#fbbf24'],
  done: ['--done', '#0f766e', '#5eead4'],
  match: ['--match', '#ccfbf1', '#134e4a'],
  match_current: ['--match-current', '#5eead4', '#0f766e'],
};

/** ターミナルの 16 色。名前も値も、xterm.js の既定と同じ */
const TERMINAL = {
  black: '#2e3436',
  red: '#cc0000',
  green: '#4e9a06',
  yellow: '#c4a000',
  blue: '#3465a4',
  magenta: '#75507b',
  cyan: '#06989a',
  white: '#d3d7cf',
  brightBlack: '#555753',
  brightRed: '#ef2929',
  brightGreen: '#8ae234',
  brightYellow: '#fce94f',
  brightBlue: '#729fcf',
  brightMagenta: '#ad7fa8',
  brightCyan: '#34e2e2',
  brightWhite: '#eeeeec',
};
export const ANSI = Object.keys(TERMINAL);

/** 標準の配色の色（名前 → #rrggbb）。配色で決めていない色は、これになる。 */
export const standardColors = (base: CustomTheme['base']): Record<string, string> =>
  Object.fromEntries([
    ...Object.entries(SCREEN).map(([name, [, light, dark]]) => [name, base === 'light' ? light : dark]),
    ...Object.entries(TERMINAL).map(([name, color]) => [name.replace(/[A-Z]/, (letter) => `_${letter.toLowerCase()}`), color]),
  ]);

/** 配色で決めた色。枠は、書いていなければ、強調の色にそろえる。 */
export const written = (colors: Record<string, string>): Record<string, string> => (colors.accent ? { focus: colors.accent, ...colors } : colors);

/** ライトかダークのときに選べる配色。id は、設定に書く名前。標準のものの title は、文言のキー（theme-choices.ts が文にする）。 */
export const themesFor = (base: CustomTheme['base'], custom: Config['themes'], plugins: Plugin[]): { id: string; title: string; colors: Record<string, string> }[] => [
  ...STANDARD.filter((theme) => theme.base === base),
  ...plugins.flatMap((plugin) => plugin.themes.filter((theme) => theme.base === base).map(({ id, title, colors }) => ({ id: `${plugin.id}.${id}`, title, colors }))),
  ...Object.entries(custom).flatMap(([id, theme]) => (theme.base === base ? [{ id, title: theme.title, colors: theme.colors }] : [])),
];

/** プラグインのページに渡す色。ページの側で何も書かなければ、背景と文字にも使う（@layer の中なので、ページに書いたものが勝つ）。 */
export function pageCss(config: Pick<Config, 'appearance' | 'themes'>, plugins: Plugin[]): string {
  const colors = Object.values(SCREEN).map(([variable, light, dark]) => `${variable}: light-dark(${light}, ${dark});`);
  const usual = "font: 13px -apple-system, BlinkMacSystemFont, 'Hiragino Sans', sans-serif;";
  return `@layer {\n:root { color-scheme: light dark; ${colors.join(' ')} }\n${themeCss(config, plugins)}\nhtml { background: var(--panel); color: var(--fg); ${usual} }\n}`;
}

/** 選んだ配色の CSS。「システム」なら、いつも標準のライトとダーク。切り替えは、標準の色と同じく、窓の外観に任せる。値は core が確かめてある。 */
export function themeCss({ appearance, themes }: Pick<Config, 'appearance' | 'themes'>, plugins: Plugin[]): string {
  const rule = (base: CustomTheme['base'], chosen: string) => {
    const colors = Object.entries(written(themesFor(base, themes, plugins).find(({ id }) => id === chosen)?.colors ?? {}));
    const variable = (name: string) => SCREEN[name]?.[0] ?? `--ansi-${name.replace(/_(.)/, (_, letter: string) => letter.toUpperCase())}`;
    return `@media (prefers-color-scheme: ${base}) { :root { ${colors.map(([name, color]) => `${variable(name)}: ${color};`).join(' ')} } }`;
  };
  const { theme } = appearance;
  return theme === 'system' ? '' : rule(theme, theme === 'light' ? appearance.light_theme : appearance.dark_theme);
}
