<script lang="ts">
  import { getPages } from '../../app/context.ts';
  import type { SidebarView } from '../../app/sidebar-view.svelte.ts';
  import { FIRST_VIEW } from '../../domain/workspace.ts';

  /** サイドバーの右の境目。つかんで幅を変える。狭めきると隠れ、隠れているときに引き出すと、また出る。ダブルクリックで、初めの幅に戻る。 */
  let { view }: { view: SidebarView } = $props();
  const pages = getPages();
  const [LEAST, MOST] = [180, 480];
  let edge: HTMLDivElement;
  /** つかむ前の形 */
  let before = $state.raw<{ hidden: boolean; width: number } | null>(null);

  function onpointermove({ clientX }: PointerEvent) {
    if (!before) return;
    const width = clientX - edge.parentElement!.getBoundingClientRect().left;
    view.change({ hidden: width < LEAST / 2, width: Math.min(MOST, Math.max(LEAST, width)) }, false);
  }
  function drop() {
    if (!before) return;
    const { width } = before;
    before = null;
    // 隠したときは、次に出すときのために、前の幅を残す
    view.change(view.now.hidden ? { width } : {});
  }
  /** やめて、元の幅に戻す。先に受けて、下には渡さない（ターミナルに届くと、中のエージェントが中断と受け取る） */
  function onkeydowncapture(event: KeyboardEvent) {
    if (event.key !== 'Escape' || !before) return;
    event.preventDefault();
    event.stopPropagation();
    view.change(before);
    before = null;
  }
</script>

<svelte:window {onkeydowncapture} />
<div
  bind:this={edge}
  class={{ dragging: before }}
  role="presentation"
  {@attach pages.over}
  onpointerdown={(event) => {
    if (event.button !== 0) return;
    event.preventDefault();
    event.currentTarget.setPointerCapture(event.pointerId);
    const { hidden, width } = view.now;
    before = { hidden, width };
  }}
  {onpointermove}
  onpointerup={drop}
  onpointercancel={drop}
  ondblclick={() => view.change({ hidden: false, width: FIRST_VIEW.width })}
></div>

<style>
  /* 線は 1px で、つかめるのは 7px */
  div {
    position: absolute;
    z-index: 1;
    inset-block: 0;
    inset-inline-end: -3px;
    width: 7px;
    cursor: col-resize;
  }

  div::after {
    position: absolute;
    inset: 0 3px;
    background: transparent;
    transition: background-color 150ms;
    content: '';
  }

  div:hover::after,
  .dragging::after {
    background: var(--accent);
  }
</style>
