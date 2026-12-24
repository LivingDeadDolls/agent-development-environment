import type { AppearanceConfig } from './config.ts';
import type { Plugin, PluginTheme } from './plugin.ts';

/** 配色の色の名前（crates/plugin/src/lib.rs の COLORS）→ app.css の変数 */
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

/** ライトかダークのときに選べる配色。id は、設定に書く名前。 */
export const themesFor = (base: PluginTheme['base'], plugins: Plugin[]): { id: string; title: string; colors: Record<string, string> }[] =>
  plugins.flatMap((plugin) => plugin.themes.filter((theme) => theme.base === base).map(({ id, title, colors }) => ({ id: `${plugin.id}.${id}`, title, colors })));

/** 選んだ配色の CSS。ライトとダークの切り替えは、標準の色と同じく、窓の外観に任せる。値は core が確かめてある。 */
export function themeCss({ light_theme, dark_theme }: Pick<AppearanceConfig, 'light_theme' | 'dark_theme'>, plugins: Plugin[]): string {
  const rule = (base: PluginTheme['base'], chosen: string) => {
    const written = themesFor(base, plugins).find(({ id }) => id === chosen)?.colors ?? {};
    // 書いていなければ、枠も強調の色にそろえる
    const colors = Object.entries(written.accent ? { focus: written.accent, ...written } : written);
    const variable = (name: string) => VARIABLES[name] ?? `--ansi-${name.replace(/_(.)/, (_, letter: string) => letter.toUpperCase())}`;
    return `@media (prefers-color-scheme: ${base}) { :root { ${colors.map(([name, color]) => `${variable(name)}: ${color};`).join(' ')} } }`;
  };
  return `${rule('light', light_theme)}\n${rule('dark', dark_theme)}`;
}
