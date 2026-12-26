<script lang="ts">
  import { getPages, getPanel } from '../../app/context.ts';

  /** サイドパネルの左の端。つかんで幅を変える。 */
  const panel = getPanel();
  const pages = getPages();
  /** 狭める限り（px） */
  const LEAST = 200;
  /** つかむ前の幅。動かしていなければ null */
  let before = $state<number | null>(null);

  function onpointermove({ clientX }: PointerEvent) {
    // 広げる限りは、SidePanel の CSS と同じ
    if (before !== null) panel.resize(Math.round(Math.max(LEAST, Math.min(innerWidth - 500, innerWidth - clientX))), false);
  }

  function drop() {
    if (before !== null) panel.resize(panel.width, true);
    before = null;
  }

  /** やめて、元の幅に戻す。先に受けて、下には渡さない（ターミナルに届くと、中のエージェントが中断と受け取る） */
  function onkeydowncapture(event: KeyboardEvent) {
    if (event.key !== 'Escape' || before === null) return;
    event.preventDefault();
    event.stopPropagation();
    panel.resize(before, false);
    before = null;
  }
</script>

<svelte:window {onkeydowncapture} />
<div
  class={{ dragging: before !== null }}
  role="presentation"
  {@attach pages.over}
  onpointerdown={(event) => {
    if (event.button !== 0) return;
    event.preventDefault();
    event.currentTarget.setPointerCapture(event.pointerId);
    before = panel.width;
  }}
  {onpointermove}
  onpointerup={drop}
  onpointercancel={drop}
></div>

<style>
  /* 線は 1px で、つかめるのは 7px（分割の境目 features/tabs/Border.svelte と同じ） */
  div {
    position: absolute;
    inset-block: 0;
    inset-inline-start: -4px;
    z-index: 4;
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
