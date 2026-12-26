import type { AppearanceConfig, Config, CustomTheme } from '../../domain/config.ts';
import type { Plugin } from '../../domain/plugin.ts';
import { STANDARD } from '../../domain/standard-themes.ts';
import { themesFor } from '../../domain/theme.ts';
import type { Translate } from '../../domain/translate.ts';

type Base = CustomTheme['base'];
/** 選んだ配色を書く項目 */
export const CHOSEN = { light: 'light_theme', dark: 'dark_theme' } as const;

/** ライトかダークのときに選べる配色。標準のもの（値は空）から並べる。 */
export const choicesFor = (t: Translate, base: Base, themes: Config['themes'], plugins: Plugin[]) => [
  { value: '', label: base === 'light' ? t('settings-theme-light') : t('settings-theme-dark') },
  ...themesFor(base, themes, plugins).map(({ id, title }) => {
    const standard = STANDARD.find((one) => one.id === id);
    return { value: id, label: standard ? t(standard.title) : title };
  }),
];

/** 「テーマ」の選択肢と、今の値。値は「system」か、明るさと配色の名前。 */
export function themeChoices(t: Translate, { appearance, themes }: Config, plugins: Plugin[]): { options: { value: string; label: string }[]; now: string } {
  const of = (base: Base) => choicesFor(t, base, themes, plugins).map(({ value, label }) => ({ value: `${base}:${value}`, label }));
  const [[light, ...lights], [dark, ...darks]] = [of('light'), of('dark')];
  const options = [{ value: 'system', label: t('settings-theme-system') }, light, dark, ...lights, ...darks];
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
