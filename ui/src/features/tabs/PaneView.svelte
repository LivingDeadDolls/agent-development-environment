<script lang="ts">
  import { tick } from 'svelte';
  import type { Tabs } from '../../app/tabs.svelte.ts';
  import type { Pane, Rect } from '../../domain/layout.ts';
  import type { TabKind } from './kind.ts';

  /** 1 つのペイン。 */
  let { task, pane, at, kinds, tabs, focused }: { task: number; pane: Pane; at: Rect; kinds: Record<string, TabKind>; tabs: Tabs; focused: boolean } = $props();
  const View = $derived(kinds[pane.kind].view);
  /** 分割して並べている */
  const beside = $derived(!!tabs.front && 'split' in tabs.front.root && tabs.zoomed === null);
  const used = $derived(tabs.front?.focused === pane.id);
  const percent = (part: number) => `${part * 100}%`;

  /**
   * 中身が自分で終わったペインを閉じる。キーボードは、今ある所に残す（次に使うペインの中身が取るので、
   * 検索欄などで打っている続きが、そのターミナルに入ってしまう）。終わった中身にあったなら、次の中身に移る。
   */
  async function exited() {
    const at = document.activeElement;
    await tabs.exited(pane.id);
    await tick();
    if (at instanceof HTMLElement && at.isConnected) at.focus();
  }
</script>

<section
  class={{ right: at.x > 0, below: at.y > 0, covered: tabs.zoomed !== null && tabs.zoomed !== pane.id, used: beside && used, idle: beside && !used }}
  data-pane={pane.id}
  style:left={percent(at.x)}
  style:top={percent(at.y)}
  style:width={percent(at.width)}
  style:height={percent(at.height)}
  onfocusin={() => !focused && tabs.focus(pane.id)}
>
  <View {task} pane={pane.id} {focused} onExit={exited} />
</section>

<style>
  section {
    position: absolute;
    display: flex;
    flex-direction: column;
    box-sizing: border-box;
    min-width: 0;
    min-height: 0;
    /* 中身の重なり順を、ペインの中で閉じる（低いペインからはみ出した xterm.js の透明な canvas が、下のペインのボタンを覆う） */
    isolation: isolate;
  }

  /* ほかのペインを広げている間。大きさは変えない（中のシェルに、大きさの変化を知らせないように） */
  .covered {
    visibility: hidden;
  }

  /* 並べているうち、今使っているもの（打ったものが届く先） */
  .used::before {
    position: absolute;
    inset: 0 0 auto;
    /* xterm.js の透明な canvas（z-index: 2）より上 */
    z-index: 3;
    height: 2px;
    background: var(--accent);
    pointer-events: none;
    content: '';
  }

  .idle > :global(*) {
    opacity: 0.6;
  }

  /* 境目の線。ペインの側に引く（境目の部品は、つかむ所だけを受け持つ） */
  .right {
    border-inline-start: 1px solid var(--line);
  }

  .below {
    border-block-start: 1px solid var(--line);
  }
</style>
