<script lang="ts">
  import type { Tabs } from '../../app/tabs.svelte.ts';
  import type { Rect, Split } from '../../domain/layout.ts';

  /** 分割の境目。つかんで動かす。at は、分けた 2 つを合わせた範囲。 */
  let { split, at, area, tabs }: { split: Split; at: Rect; area: HTMLElement | undefined; tabs: Tabs } = $props();
  const sideways = $derived(split.direction === 'right');
  let dragging = $state(false);

  /** core と同じ範囲に収める（放したときに、跳ねて戻らないように） */
  const LIMIT = 0.1;
  function onpointermove(event: PointerEvent) {
    if (!dragging || !area) return;
    const all = area.getBoundingClientRect();
    const ratio = sideways ? ((event.clientX - all.left) / all.width - at.x) / at.width : ((event.clientY - all.top) / all.height - at.y) / at.height;
    tabs.drag(split.id, Math.min(1 - LIMIT, Math.max(LIMIT, ratio)));
  }

  function drop() {
    if (dragging) void tabs.drop(split.id, split.ratio);
    dragging = false;
  }

  const percent = (part: number) => `${part * 100}%`;
</script>

<div
  class={{ sideways, dragging }}
  role="presentation"
  style:left={percent(at.x + (sideways ? at.width * split.ratio : 0))}
  style:top={percent(at.y + (sideways ? 0 : at.height * split.ratio))}
  style:width={sideways ? null : percent(at.width)}
  style:height={sideways ? percent(at.height) : null}
  onpointerdown={(event) => {
    if (event.button !== 0) return;
    event.preventDefault();
    event.currentTarget.setPointerCapture(event.pointerId);
    dragging = true;
  }}
  {onpointermove}
  onpointerup={drop}
  onpointercancel={drop}
></div>

<style>
  /* 線は 1px で、つかめるのは 7px */
  div {
    position: absolute;
    z-index: 1;
    height: 7px;
    margin-block-start: -3px;
    cursor: row-resize;
  }

  .sideways {
    width: 7px;
    height: auto;
    margin-block-start: 0;
    margin-inline-start: -3px;
    cursor: col-resize;
  }

  div::after {
    position: absolute;
    inset: 3px 0;
    background: transparent;
    transition: background-color 150ms;
    content: '';
  }

  .sideways::after {
    inset: 0 3px;
  }

  div:hover::after,
  .dragging::after {
    background: var(--accent);
  }
</style>
