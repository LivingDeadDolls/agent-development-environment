import type { Config, CustomTheme } from './config.ts';
import type { Plugin } from './plugin.ts';

/** 配色の色の名前（crates/kernel/src/theme.rs の COLORS）→ app.css の変数 */
const VARIABLES: Record<string, string> = {
  background: '--bg',
  panel: '--panel',
  raised: '--raised',
  text: '--fg',
  muted: '--muted',
  line: '--line',
  accent: '--accent',
  on_accent: '--on-accent',
  focus: '--focus',
  error: '--err',
  blocked: '--warn',
  done: '--done',
  match: '--match',
  match_current: '--match-current',
};

/** ターミナルの 16 色。名前は xterm.js と同じ */
export const ANSI = ['black', 'red', 'green', 'yellow', 'blue', 'magenta', 'cyan', 'white', 'brightBlack', 'brightRed', 'brightGreen', 'brightYellow', 'brightBlue', 'brightMagenta', 'brightCyan', 'brightWhite'] as const;

/** 配色で変えられる色の名前の全部 */
export const COLORS = [...Object.keys(VARIABLES), ...ANSI.map((name) => name.replace(/[A-Z]/, (letter) => `_${letter.toLowerCase()}`))];

/** 色の名前 → app.css の変数 */
export const variable = (name: string): string => VARIABLES[name] ?? `--ansi-${name.replace(/_(.)/, (_, letter: string) => letter.toUpperCase())}`;

/** 配色で決めた色。枠は、書いていなければ、強調の色にそろえる。 */
export const written = (colors: Record<string, string>): Record<string, string> => (colors.accent ? { focus: colors.accent, ...colors } : colors);

/** ライトかダークのときに選べる配色。id は、設定に書く名前。 */
export const themesFor = (base: CustomTheme['base'], custom: Config['themes'], plugins: Plugin[]): { id: string; title: string; colors: Record<string, string> }[] => [
  ...plugins.flatMap((plugin) => plugin.themes.filter((theme) => theme.base === base).map(({ id, title, colors }) => ({ id: `${plugin.id}.${id}`, title, colors }))),
  ...Object.entries(custom).flatMap(([id, theme]) => (theme.base === base ? [{ id, title: theme.title, colors: theme.colors }] : [])),
];

/** 選んだ配色の CSS。ライトとダークの切り替えは、標準の色と同じく、窓の外観に任せる。値は core が確かめてある。 */
export function themeCss({ appearance, themes }: Pick<Config, 'appearance' | 'themes'>, plugins: Plugin[]): string {
  const rule = (base: CustomTheme['base'], chosen: string) => {
    const colors = Object.entries(written(themesFor(base, themes, plugins).find(({ id }) => id === chosen)?.colors ?? {}));
    return `@media (prefers-color-scheme: ${base}) { :root { ${colors.map(([name, color]) => `${variable(name)}: ${color};`).join(' ')} } }`;
  };
  return `${rule('light', appearance.light_theme)}\n${rule('dark', appearance.dark_theme)}`;
}
