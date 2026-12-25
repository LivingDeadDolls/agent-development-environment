import { locale } from './clock.ts';

/** 名前を並べた 1 つの文。区切り方は、画面の言語に合わせる。 */
export const listed = (names: string[]): string => new Intl.ListFormat(locale(), { style: 'narrow' }).format(names);
