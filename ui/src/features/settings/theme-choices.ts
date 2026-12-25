import type { AppearanceConfig, Config, CustomTheme } from '../../domain/config.ts';
import type { Plugin } from '../../domain/plugin.ts';
import { standardColors, themesFor } from '../../domain/theme.ts';
import type { Translate } from '../../domain/translate.ts';

type Base = CustomTheme['base'];
/** 選べる配色 1 つ。colors は、見本 */
export interface Choice {
  value: string;
  label: string;
  colors: string[];
}
/** 選んだ配色を書く項目 */
export const CHOSEN = { light: 'light_theme', dark: 'dark_theme' } as const;

/** 見本に出す色 */
const SHOWN = ['panel', 'text', 'red', 'green', 'yellow', 'blue', 'magenta', 'cyan'];

/** ライトかダークのときに選べる配色と、色の見本。標準のもの（値は空）から並べる。 */
export function choicesFor(t: Translate, base: Base, themes: Config['themes'], plugins: Plugin[]): Choice[] {
  const shown = (colors: Record<string, string>) => SHOWN.map((name) => ({ ...standardColors(base), ...colors })[name]);
  return [
    { value: '', label: base === 'light' ? t('settings-theme-light') : t('settings-theme-dark'), colors: shown({}) },
    ...themesFor(base, themes, plugins).map(({ id, title, colors }) => ({ value: id, label: title, colors: shown(colors) })),
  ];
}

/** 「テーマ」の選択肢と、今の値。値は「system」か、明るさと配色の名前。 */
export function themeChoices(t: Translate, { appearance, themes }: Config, plugins: Plugin[]): { options: Choice[]; now: string } {
  const of = (base: Base) => choicesFor(t, base, themes, plugins).map((choice) => ({ ...choice, value: `${base}:${choice.value}` }));
  const [[light, ...lights], [dark, ...darks]] = [of('light'), of('dark')];
  const options = [{ value: 'system', label: t('settings-theme-system'), colors: [] }, light, dark, ...lights, ...darks];
  const chosen = `${appearance.theme}:${appearance.theme === 'system' ? '' : appearance[CHOSEN[appearance.theme]]}`;
  // 選んでいた配色が無くなっていれば、標準の色になっている
  const now = appearance.theme === 'system' ? 'system' : options.some(({ value }) => value === chosen) ? chosen : `${appearance.theme}:`;
  return { options, now };
}

/** themeChoices の値を選んだときに、変える設定。 */
export function themeChange(value: string): Partial<AppearanceConfig> {
  if (value === 'system') return { theme: value };
  const base = value.startsWith('light:') ? 'light' : 'dark';
  return { theme: base, [CHOSEN[base]]: value.slice(base.length + 1) };
}
