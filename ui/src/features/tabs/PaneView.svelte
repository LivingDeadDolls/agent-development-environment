<script lang="ts">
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
  }
  let { task, pane, at, kinds, tabs, focused }: Props = $props();
  const t = getTranslate();
  const active = $derived(pane.tabs.find((tab) => tab.id === pane.active) ?? pane.tabs[0]);
  const View = $derived(kinds[active.kind].view);
  /** 窓の上の端にあるタブ列だけ、空いている所をつかむと窓が動く */
  const grip = $derived(at.y === 0 ? { 'data-tauri-drag-region': true } : {});
  const percent = (part: number) => `${part * 100}%`;
</script>

<section
  class={{ right: at.x > 0, below: at.y > 0 }}
  style:left={percent(at.x)}
  style:top={percent(at.y)}
  style:width={percent(at.width)}
  style:height={percent(at.height)}
  onfocusin={() => !focused && tabs.select(pane.active)}
>
  <div class="title-row" {...grip}>
    <TabStrip {pane} {kinds} {tabs} />
    <IconButton icon="plus" label={t('tab-new')} onclick={() => tabs.add(pane.id)} />
    <div class="gap" {...grip}></div>
    <IconButton icon="split-right" label={t('pane-split-right')} onclick={() => tabs.split(pane.id, 'right')} />
    <IconButton icon="split-down" label={t('pane-split-down')} onclick={() => tabs.split(pane.id, 'down')} />
  </div>
  {#key active.id}
    <View {task} tab={active.id} {focused} onExit={() => tabs.exited(active.id)} />
  {/key}
</section>

<style>
  section {
    position: absolute;
    display: flex;
    flex-direction: column;
    box-sizing: border-box;
    min-width: 0;
    min-height: 0;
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
