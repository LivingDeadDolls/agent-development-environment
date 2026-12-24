import type { CustomTheme } from '../../domain/config.ts';
import { COLORS, variable } from '../../domain/theme.ts';

/** 標準の配色の色（名前 → #rrggbb）。配色で決めていない色は、これになる。値は app.css だけにあるので、画面から読む。 */
export function standardColors(base: CustomTheme['base']): Record<string, string> {
  // 選んでいる配色を外して読む。描く前に戻すので、画面は変わらない
  const chosen = document.adoptedStyleSheets;
  document.adoptedStyleSheets = [];
  const probe = document.body.appendChild(document.createElement('i'));
  probe.style.colorScheme = base;
  const read = (name: string) => {
    probe.style.color = `var(${variable(name)})`;
    const parts = getComputedStyle(probe).color.match(/\d+/g) ?? [];
    return `#${parts.map((part) => Number(part).toString(16).padStart(2, '0')).join('')}`;
  };
  const colors = Object.fromEntries(COLORS.map((name) => [name, read(name)]));
  probe.remove();
  document.adoptedStyleSheets = chosen;
  return colors;
}
