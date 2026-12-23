<script lang="ts">
  import { tick } from 'svelte';
  import { getTranslate } from '../../app/context.ts';
  import type { Tabs } from '../../app/tabs.svelte.ts';
  import IconButton from '../../components/IconButton.svelte';
  import type { Pane, Rect } from '../../domain/layout.ts';
  import type { TabKind } from './kind.ts';
  import TabStrip from './TabStrip.svelte';

  /** タブ列と、前に出ているタブの中身。 */
  interface Props {
    task: number;
    pane: Pane;
    at: Rect;
    kinds: Record<string, TabKind>;
    tabs: Tabs;
    focused: boolean;
    /** 分割しているか */
    divided: boolean;
  }
  let { task, pane, at, kinds, tabs, focused, divided }: Props = $props();
  const t = getTranslate();
  const active = $derived(pane.tabs.find((tab) => tab.id === pane.active) ?? pane.tabs[0]);
  const View = $derived(kinds[active.kind].view);
  /** 窓の上の端にあるタブ列だけ、空いている所をつかむと窓が動く */
  const grip = $derived(at.y === 0 ? { 'data-tauri-drag-region': true } : {});
  const percent = (part: number) => `${part * 100}%`;

  /**
   * 中身が自分で終わったタブを閉じる。キーボードは、今ある所に残す（次に前に出る中身が取るので、
   * 検索欄などで打っている続きが、そのターミナルに入ってしまう）。終わった中身にあったなら、次の中身に移る。
   */
  async function exited(tab: number) {
    const at = document.activeElement;
    await tabs.exited(tab);
    await tick();
    if (at instanceof HTMLElement && at.isConnected) at.focus();
  }
  const zoomed = $derived(tabs.zoomed === pane.id);
</script>

<section
  class={{ right: at.x > 0, below: at.y > 0, covered: tabs.zoomed !== null && !zoomed }}
  data-pane={pane.id}
  style:left={percent(at.x)}
  style:top={percent(at.y)}
  style:width={percent(at.width)}
  style:height={percent(at.height)}
  onfocusin={({ target }) => !focused && !(target as Element).closest('[popover]') && tabs.select(pane.active)}
>
  <div class="title-row" {...grip}>
    <TabStrip {pane} {kinds} {tabs} />
    <IconButton icon="plus" label={t('tab-new')} onclick={() => tabs.add(pane.id)} />
    <div class="gap" {...grip}></div>
    {#if divided}<IconButton icon={zoomed ? 'collapse' : 'expand'} label={zoomed ? t('pane-unzoom') : t('pane-zoom')} onclick={() => tabs.zoom(pane.id)} />{/if}
  </div>
  <!-- 番号は、中身ごとに決めておく（onExit が遅れて呼ばれても、そのとき前に出ている別のタブを閉じないように） -->
  {#each [active.id] as tab (tab)}
    <View {task} {tab} {focused} onExit={() => exited(tab)} />
  {/each}
</section>

<style>
  section {
    position: absolute;
    display: flex;
    flex-direction: column;
    box-sizing: border-box;
    min-width: 0;
    min-height: 0;
    /* 中身の重なり順を、区画の中で閉じる（低い区画からはみ出した xterm.js の透明な canvas が、下の区画のボタンを覆う） */
    isolation: isolate;
  }

  /* ほかの区画を広げている間。大きさは変えない（中のシェルに、大きさの変化を知らせないように） */
  .covered {
    visibility: hidden;
  }

  /* 境目の線。区画の側に引く（境目の部品は、つかむ所だけを受け持つ） */
  .right {
    border-inline-start: 1px solid var(--line);
  }

  .below {
    border-block-start: 1px solid var(--line);
  }

  .title-row {
    min-width: 0;
    padding-inline-end: var(--space-1);
    background: var(--bg);
  }

  .gap {
    flex: 1;
    align-self: stretch;
  }
</style>
