/** 名前を並べた 1 つの文。区切り方は、画面の言語に合わせる。 */
export const listed = (names: string[]): string => new Intl.ListFormat(globalThis.document?.documentElement.lang || undefined, { style: 'narrow' }).format(names);
