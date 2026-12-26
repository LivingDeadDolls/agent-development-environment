<script lang="ts">
  import { tick } from 'svelte';
  import { getSettings } from '../../app/context.ts';
  import type { Tabs } from '../../app/tabs.svelte.ts';
  import type { Pane, Rect } from '../../domain/layout.ts';
  import type { KindOf } from './kind.ts';
  import PaneHead from './PaneHead.svelte';

  /** 1 つのペイン。divided は、一緒に見せるペインがあるか。shown でないときは、隠して持っているだけ。 */
  let { task, pane, at, divided, shown, kindOf, tabs, focused }: { task: number; pane: Pane; at: Rect; divided: boolean; shown: boolean; kindOf: KindOf; tabs: Tabs; focused: boolean } = $props();
  const settings = getSettings();
  const kind = $derived(kindOf(pane));
  const { view: View, bare } = $derived(kind);
  /** 分割して並べている */
  const beside = $derived(divided && tabs.zoomed === null);
  const covered = $derived(!shown || (tabs.zoomed !== null && tabs.zoomed !== pane.id));
  const used = $derived(tabs.front?.focused === pane.id);
  const percent = (part: number) => `${part * 100}%`;

  let section: HTMLElement;
  // 中身がキーボードを受け取らなければ、ペインが受け取る。前に使っていたターミナルに、打ったものが入り続けないように。
  // 中身の $effect は、これより先に動く。iframe の中のことは、ここからは分からないので、中身に任せる
  $effect(() => {
    if (focused && !section.contains(document.activeElement) && !section.querySelector('iframe')) section.focus({ preventScroll: true });
  });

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

<!-- tabindex: 中身のどこを押しても、使っているペインになる -->
<!-- focused ではなく used: ダイアログを閉じると、使っていたペインにキーボードが戻る。それを選び直したと数えると、ダイアログで開いたタブが、後ろに隠れる -->
<section
  bind:this={section}
  tabindex="-1"
  class={{ right: at.x > 0, below: at.y > 0, covered, bare, used: beside && used, idle: beside && !used && settings.config.appearance.dim_unused }}
  data-pane={pane.id}
  style:left={percent(at.x)}
  style:top={percent(at.y)}
  style:width={percent(at.width)}
  style:height={percent(at.height)}
  onfocusin={() => shown && !used && tabs.focus(pane.id)}
>
  {#if divided || pane.kind === 'terminal'}<PaneHead {task} {pane} {kind} {divided} {used} {covered} {tabs} />{/if}
  <View {task} pane={pane.id} kind={pane.kind} data={pane.data} {focused} {divided} shown={!covered} onData={(data) => tabs.setData(pane.id, data)} onExit={exited} />
</section>

<style>
  section {
    position: absolute;
    display: flex;
    flex-direction: column;
    box-sizing: border-box;
    min-width: 0;
    min-height: 0;
    outline: none;
    /* 中身の重なり順を、ペインの中で閉じる（低いペインからはみ出した xterm.js の透明な canvas が、下のペインのボタンを覆う） */
    isolation: isolate;
  }

  /* 下に敷いたものを見せるペインがあれば、全体（TabArea）ではなく、ほかのペインと、見出しだけを塗る */
  :global(.holed) > section:not(.bare),
  .bare > :global(.head) {
    background: var(--panel-veil);
  }

  /* 出ていないときと、ほかのペインを広げている間。大きさは変えない（中のシェルに、大きさの変化を知らせないように） */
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
    background: var(--focus);
    pointer-events: none;
    content: '';
  }

  /* 薄くするのは、地に載っているものだけ。中身が自分で地を塗るもの（bare）は、塗った所（.painted）の中を薄くする（地ごと薄くすると、背景の画像が明るく見える） */
  .idle:not(.bare) > :global(*),
  .idle.bare > :global(.head > *),
  .idle.bare :global(.painted > *) {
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
