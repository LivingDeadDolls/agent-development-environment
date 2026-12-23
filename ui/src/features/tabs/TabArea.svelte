<script lang="ts">
  import { onMount, untrack } from 'svelte';
  import { getHost, getOpenTabs } from '../../app/context.ts';
  import { arrange, half, type Tab } from '../../domain/layout.ts';
  import Border from './Border.svelte';
  import CloseTabDialog from './CloseTabDialog.svelte';
  import type { TabKind } from './kind.ts';
  import NoTabs from './NoTabs.svelte';
  import PaneView from './PaneView.svelte';

  /** タスクのタブと分割。タスクごとに作り直す。changes が増えたら、ほかで並びが変わったので、読み直す。covered は、上にダイアログを出している間。 */
  let { task, kinds, changes, covered }: { task: number; kinds: Record<string, TabKind>; changes: number; covered: boolean } = $props();
  const tabs = untrack(() => getOpenTabs()(task));
  const arranged = $derived(arrange(tabs.layout?.root ?? null));
  const title = (tab: Tab) => kinds[tab.kind].title(tabs.label(tab));

  const WHOLE = { x: 0, y: 0, width: 1, height: 1 };
  /** タブを落とす所の印 */
  const drop = $derived.by(() => {
    const { dropAt, zoomed } = tabs;
    const target = arranged.panes.find(({ pane }) => pane.id === dropAt?.pane);
    return dropAt && target && half(zoomed ? WHOLE : target.at, dropAt.side);
  });
  const percent = (part: number) => `${part * 100}%`;

  let area = $state<HTMLDivElement>();

  onMount(() => tabs.watchCommands());

  const host = getHost();
  $effect(() => {
    void changes;
    void tabs.load();
  });
  onMount(() => {
    return host.onMenu((command) => {
      // ダイアログを出している間は、後ろのタブを動かさない
      if (document.querySelector('dialog[open]')) return;
      if (command === 'tab-new') void tabs.add();
      else if (command === 'tab-close') tabs.closeFocused();
      else if (command === 'pane-zoom') void tabs.zoom();
      else if (command === 'pane-equalize') void tabs.equalize();
    });
  });
</script>

<div class="area" bind:this={area}>
  <!-- 確認や一覧を出している間は、どこにも向けない。閉じた後に向け直すと、消えたタブではなく、次のタブに打てる -->
  {#each arranged.panes as { pane, at } (pane.id)}
    <PaneView {task} {pane} at={tabs.zoomed === pane.id ? WHOLE : at} {kinds} {tabs} focused={tabs.layout?.focused === pane.id && !tabs.closing && !covered} divided={arranged.panes.length > 1} />
  {/each}
  {#each tabs.zoomed ? [] : arranged.borders as { split, at } (split.id)}
    <Border {split} {at} {area} {tabs} />
  {/each}
  {#if drop}
    <div class="drop" style:left={percent(drop.x)} style:top={percent(drop.y)} style:width={percent(drop.width)} style:height={percent(drop.height)}></div>
  {/if}
  {#if tabs.layout && !tabs.layout.root}
    <NoTabs onAdd={() => tabs.add()} />
  {/if}
</div>
{#if tabs.closing}
  <CloseTabDialog title={title(tabs.closing)} run={tabs.closeAsked} onClose={() => (tabs.closing = null)} />
{/if}

<style>
  .area {
    position: relative;
    display: flex;
    flex: 1;
    flex-direction: column;
    min-height: 0;
    background: var(--panel);
  }

  .drop {
    position: absolute;
    /* 端末の canvas と、境目より上 */
    z-index: 4;
    box-sizing: border-box;
    border: 1px solid var(--accent);
    background: color-mix(in srgb, var(--accent) 15%, transparent);
    pointer-events: none;
  }
</style>
