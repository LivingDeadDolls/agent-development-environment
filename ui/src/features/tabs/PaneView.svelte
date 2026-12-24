<script lang="ts">
  import { tick } from 'svelte';
  import { getSettings, getTranslate } from '../../app/context.ts';
  import type { Tabs } from '../../app/tabs.svelte.ts';
  import Badge from '../../components/Badge.svelte';
  import IconButton from '../../components/IconButton.svelte';
  import type { Pane, Rect } from '../../domain/layout.ts';
  import type { KindOf } from './kind.ts';
  import TabIcon from './TabIcon.svelte';

  /** 1 つのペイン。divided は、一緒に見せるペインがあるか。shown でないときは、隠して持っているだけ。 */
  let { task, pane, at, divided, shown, kindOf, tabs, focused }: { task: number; pane: Pane; at: Rect; divided: boolean; shown: boolean; kindOf: KindOf; tabs: Tabs; focused: boolean } = $props();
  const t = getTranslate();
  const settings = getSettings();
  const { view: View, icon, title, bare } = $derived(kindOf(pane));
  /** 分割して並べている */
  const beside = $derived(divided && tabs.zoomed === null);
  const covered = $derived(!shown || (tabs.zoomed !== null && tabs.zoomed !== pane.id));
  const used = $derived(tabs.front?.focused === pane.id);
  const badge = $derived(tabs.badge(pane));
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

  /** 見出しを押しても、ターミナルからキーボードを奪わない */
  function press(event: MouseEvent) {
    event.preventDefault();
    if (!used) void tabs.focus(pane.id);
  }

  /** 広げられるのは、使っているペインだけ */
  async function zoom() {
    if (!used) await tabs.focus(pane.id);
    if (used) tabs.zoom();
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
  {#if divided}
    <div class="head" role="presentation" onmousedown={press}>
      <TabIcon {icon} command={tabs.label(pane).command} size={12} /><span class="name">{title(tabs.label(pane))}</span>{#if badge}<Badge text={badge} />{/if}
      <IconButton icon={tabs.zoomed === null ? 'expand' : 'collapse'} size={12} label={tabs.zoomed === null ? t('pane-zoom') : t('pane-unzoom')} onclick={zoom} />
    </div>
  {/if}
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

  /* 左は、ターミナルの文字とそろえる */
  .head {
    display: flex;
    flex: none;
    gap: var(--space-1);
    align-items: center;
    height: 24px;
    padding-inline: var(--space-2) var(--space-1);
    color: var(--muted);
    font-size: var(--text-s);
  }

  /* 下に敷いたものを見せるペインがあれば、全体（TabArea）ではなく、ほかのペインと、見出しだけを塗る */
  :global(.holed) > section:not(.bare),
  .bare > .head {
    background: var(--panel-veil);
  }

  .name {
    overflow: hidden;
    flex: 1;
    text-overflow: ellipsis;
    white-space: nowrap;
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
