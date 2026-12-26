<script lang="ts">
  import { getPages } from '../../app/context.ts';

  /** 決めた大きさの画面の、右下の角。つかんで大きさを変える。scale は、ページの 1px が画面の何 px か。画面は真ん中に置くので、両側に広がる。 */
  let { size, scale, onSize }: { size: [number, number]; scale: number; onSize: (size: [number, number], done: boolean) => void } = $props();
  const pages = getPages();
  let start: { x: number; y: number; size: [number, number]; scale: number } | null = null;

  const now = ({ clientX, clientY }: PointerEvent): [number, number] => {
    const side = (before: number, moved: number) => Math.max(200, Math.min(4000, Math.round(before + (moved * 2) / start!.scale)));
    return [side(start!.size[0], clientX - start!.x), side(start!.size[1], clientY - start!.y)];
  };
</script>

<div
  role="presentation"
  {@attach pages.over}
  onpointerdown={(event) => {
    if (event.button !== 0) return;
    event.preventDefault();
    event.currentTarget.setPointerCapture(event.pointerId);
    start = { x: event.clientX, y: event.clientY, size, scale };
  }}
  onpointermove={(event) => start && onSize(now(event), false)}
  onpointerup={(event) => {
    if (start) onSize(now(event), true);
    start = null;
  }}
></div>

<style>
  div {
    position: absolute;
    inset: auto -12px -12px auto;
    width: 16px;
    height: 16px;
    border-block-end: 2px solid var(--muted);
    border-inline-end: 2px solid var(--muted);
    border-end-end-radius: var(--radius-s);
    cursor: nwse-resize;
    touch-action: none;
  }

  div:hover {
    border-color: var(--accent);
  }
</style>
