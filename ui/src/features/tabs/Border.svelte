<script lang="ts">
  import { getPages } from '../../app/context.ts';
  import type { Tabs } from '../../app/tabs.svelte.ts';
  import type { Rect, Split } from '../../domain/layout.ts';

  /** 分割の境目。つかんで動かす。at は、分けた 2 つを合わせた範囲。 */
  let { split, at, area, tabs }: { split: Split; at: Rect; area: HTMLElement | undefined; tabs: Tabs } = $props();
  const pages = getPages();
  const sideways = $derived(split.direction === 'right');
  let dragging = $state(false);
  /** 動かした先の割合。split は、動かしている間に、ほかの操作で並びが届くと、元の値に戻る */
  let ratio = 0;

  /** 狭めたほうに残す大きさ（px）。タブ列のボタンが見える程度 */
  const LEAST = 100;
  function onpointermove(event: PointerEvent) {
    if (!dragging || !area) return;
    const all = area.getBoundingClientRect();
    const [size, from] = sideways ? [all.width * at.width, event.clientX - all.left - all.width * at.x] : [all.height * at.height, event.clientY - all.top - all.height * at.y];
    // 両方に残せないほど狭ければ、真ん中
    const least = Math.min(LEAST, size / 2);
    ratio = Math.min(size - least, Math.max(least, from)) / size;
    tabs.drag(split.id, ratio);
  }

  function drop() {
    if (dragging) void tabs.drop(split.id, ratio);
    dragging = false;
  }

  /** やめて、元の幅に戻す。先に受けて、下には渡さない（ターミナルに届くと、中のエージェントが中断と受け取る） */
  function onkeydowncapture(event: KeyboardEvent) {
    if (event.key !== 'Escape' || !dragging) return;
    event.preventDefault();
    event.stopPropagation();
    dragging = false;
    void tabs.load();
  }

  const percent = (part: number) => `${part * 100}%`;
</script>

<svelte:window {onkeydowncapture} />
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
    ratio = split.ratio;
    dragging = true;
  }}
  {onpointermove}
  onpointerup={drop}
  onpointercancel={drop}
  {@attach pages.over}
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
