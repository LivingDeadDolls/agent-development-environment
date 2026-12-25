<script lang="ts">
  import type { GraphRow } from '../domain/history.ts';

  /** コミットの履歴の図の 1 行。枝の線と、コミットの点。height は行の高さ（px）、here は、今いるコミットか。 */
  let { row, height, here }: { row: GraphRow; height: number; here: boolean } = $props();
  /** 列の幅（px）と、描く列の数（枝が多いときは、残りを切る）と、色の数（app.css の --lane-*） */
  const STEP = 12;
  const MOST = 12;
  const COLORS = 6;
  const middle = $derived(height / 2);
  const x = (at: number) => STEP * at + STEP / 2;
  const color = (number: number) => `var(--lane-${number % COLORS})`;
  /** 列が替わるなら、なめらかに曲げる */
  const line = (from: number, top: number, to: number, bottom: number) =>
    from === to ? `M${x(from)} ${top}V${bottom}` : `M${x(from)} ${top}C${x(from)} ${(top + bottom) / 2} ${x(to)} ${(top + bottom) / 2} ${x(to)} ${bottom}`;
</script>

<svg width={Math.min(row.width, MOST) * STEP} {height} fill="none" stroke-width="1.6" aria-hidden="true">
  {#each row.passes as { at, color: own } (at)}<path d={line(at, 0, at, height)} style:stroke={color(own)} />{/each}
  {#each row.joins as { at, color: own } (at)}<path d={line(at, 0, row.at, middle)} style:stroke={color(own)} />{/each}
  {#each row.forks as { at, color: own }, i (i)}<path d={line(row.at, middle, at, height)} style:stroke={color(own)} />{/each}
  <circle class={{ here }} cx={x(row.at)} cy={middle} r={here ? 4.5 : 3.5} style:stroke={color(row.color)} style:--own={color(row.color)} />
</svg>

<style>
  svg {
    flex: none;
  }

  circle {
    fill: var(--own);
  }

  .here {
    fill: var(--panel);
  }
</style>
