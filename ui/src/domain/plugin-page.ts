import type { PageRow } from './plugin.ts';

/** 棒の列の見出し。無い枠がある行でも、同じ枠が同じ列に並ぶように、どの行かで一番後ろに来た順に並べる。 */
export function meterColumns(rows: Pick<PageRow, 'meters'>[]): string[] {
  const places = new Map<string, number>();
  for (const { meters } of rows) for (const [i, { title }] of meters.entries()) places.set(title, Math.max(places.get(title) ?? 0, i));
  return [...places].sort(([, a], [, b]) => a - b).map(([title]) => title);
}
